use super::*;
use std::process::Command;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
#[derive(Default)]
pub struct Panel {
    pub open: bool,
    album: bool,
    grouped: bool,
    stop: Arc<AtomicBool>,
    workers: usize,
    scope: Scope,
    pending: Option<Receiver<Result<Vec<Job>>>>,
    status: String,
}
pub(crate) fn measure(files: &[Song]) -> Result<[String; 2]> {
    ensure!(!files.is_empty(), "Check tracks first");
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-nostdin",
        "-hide_banner",
        "-nostats",
        "-xerror",
        "-filter_complex_threads",
        "1",
    ]);
    let mut graph = String::new();
    for (i, f) in files.iter().enumerate() {
        cmd.args([
            "-err_detect",
            "explode",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(&f.path);
        graph.push_str(&format!("[{i}:a:0]asetpts=PTS-STARTPTS[a{i}];"));
    }
    for i in 0..files.len() {
        graph.push_str(&format!("[a{i}]"));
    }
    graph.push_str(&format!("concat=n={}:v=0:a=1,replaygain[out]", files.len()));
    let r = cmd
        .args([
            "-filter_complex",
            &graph,
            "-map",
            "[out]",
            "-f",
            "null",
            "-",
        ])
        .output()?;
    ensure!(
        r.status.success(),
        "FFmpeg ReplayGain analysis failed. Check the files and FFmpeg filters."
    );
    let log = String::from_utf8_lossy(&r.stderr);
    let value = |key: &str| -> Result<f64> {
        let n = log
            .lines()
            .rev()
            .filter(|l| l.starts_with("[Parsed_replaygain_"))
            .find_map(|l| l.split_once(key))
            .and_then(|(_, s)| s.split_whitespace().next())
            .context("No ReplayGain result")?
            .parse::<f64>()?;
        ensure!(n.is_finite(), "Invalid measurement");
        Ok(n)
    };
    let gain = value("track_gain =")?;
    let peak = value("track_peak =")?;
    ensure!(peak > 0., "Silent track • no gain applied");
    Ok([format!("{gain:+.2} dB"), format!("{peak:.6}")])
}
#[cfg(test)]
pub(crate) fn analyze(files: Vec<Song>, album: bool) -> Result<Vec<Job>> {
    analyze_parallel(files, album, false, 2, &AtomicBool::new(false))
}
fn analyze_parallel(
    files: Vec<Song>,
    album: bool,
    grouped: bool,
    workers: usize,
    stop: &AtomicBool,
) -> Result<Vec<Job>> {
    ensure!(!files.is_empty(), "Check one or more tracks");
    for s in &files {
        ensure!(!stop.load(Ordering::Acquire), "Analysis cancelled");
        let info = convert::probe(&s.path)?;
        ensure!(
            matches!(info.codec.as_str(), "flac" | "mp3") && info.channels <= 2,
            "Select mono or stereo FLAC or MP3 files"
        );
    }
    let mut groups = vec![None; files.len()];
    if album {
        let mut sets = std::collections::BTreeMap::new();
        for (i, s) in files.iter().enumerate() {
            let key = if grouped {
                let mut folder = s
                    .path
                    .parent()
                    .context("Missing album directory")?
                    .to_owned();
                if matching::disc_folder(&s.path).is_some() {
                    folder.pop();
                }
                ensure!(
                    !s.tags[2].trim().is_empty(),
                    "Album grouping requires album titles"
                );
                (
                    folder,
                    s.tags[2].trim().to_lowercase(),
                    s.tags[7].trim().to_lowercase(),
                )
            } else {
                Default::default()
            };
            sets.entry(key).or_insert_with(Vec::new).push(i);
        }
        for indices in sets.into_values() {
            ensure!(!stop.load(Ordering::Acquire), "Analysis cancelled");
            let songs: Vec<_> = indices.iter().map(|&i| files[i].clone()).collect();
            let gain = measure(&songs)?;
            for i in indices {
                groups[i] = Some(gain.clone());
            }
        }
    }
    let results: Vec<std::sync::OnceLock<Result<[String; 2]>>> =
        (0..files.len()).map(|_| Default::default()).collect();
    convert::parallel(files.len(), workers, stop, |i| {
        results[i]
            .get_or_init(|| measure(std::slice::from_ref(&files[i])))
            .is_ok()
    });
    let mut list = Vec::new();
    ensure!(!stop.load(Ordering::Acquire), "Analysis cancelled");
    for ((song, result), group) in files.into_iter().zip(results).zip(groups) {
        let mut tags = song.tags.clone();
        let [gain, peak] = result
            .into_inner()
            .context("Missing measurement")?
            .with_context(|| song.path.display().to_string())?;
        tags[73] = gain;
        tags[74] = peak;
        if let Some([g, p]) = &group {
            tags[75] = g.clone();
            tags[76] = p.clone();
        }
        if tags != song.tags {
            list.push(Job {
                dest: song.path.clone(),
                song,
                tags,
                target: None,
            });
        }
    }
    ensure!(!list.is_empty(), "ReplayGain already matches");
    Ok(list)
}
impl App {
    pub fn open_gain(&mut self) {
        self.gain.scope = Scope::for_app(self);
        if self.gain.workers == 0 {
            self.gain.workers = convert::cpu_count().min(4);
        }
        self.gain.open = true;
    }
    pub fn gain_dialog(&mut self, ctx: &eg::Context) {
        let p = &mut self.gain;
        if !p.open {
            return;
        }
        if let Some(rx) = &p.pending {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
            match rx.try_recv() {
                Ok(result) => {
                    p.pending = None;
                    let result = if p.stop.load(Ordering::Acquire) {
                        Err(anyhow::anyhow!("Analysis cancelled"))
                    } else {
                        result
                    };
                    match result.and_then(|jobs| {
                        ensure!(self.cover.is_none(), "Reset queued artwork first");
                        validate(&self.root, &jobs)?;
                        Ok(jobs)
                    }) {
                        Ok(jobs) => {
                            self.jobs = jobs;
                            p.open = false;
                            p.status.clear();
                            return;
                        }
                        Err(e) => p.status = e.to_string(),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    p.pending = None;
                    p.status = "Analysis interrupted".into();
                }
                _ => (),
            }
        }
        dialog(ctx, "gain", "ReplayGain".into(), |ui| {
            ui.label("Mono or stereo MP3 and FLAC • Metadata only");
            ui.add_enabled_ui(p.pending.is_none(), |ui| {
                p.scope.ui(ui, &self.songs, self.browser.focus.as_ref());
                ui.horizontal(|ui| {
                    ui.label("Parallel tracks");
                    ui.add(DragValue::new(&mut p.workers).range(1..=convert::cpu_count()));
                });
                ui.checkbox(&mut p.album, "Calculate album gain");
                if p.album {
                    ui.checkbox(&mut p.grouped, "Separate by folder, album and album artist");
                    ui.small(if p.grouped {
                        "CD and Disc folders share their parent."
                    } else {
                        "All selected tracks form one album."
                    });
                }
            });
            ui.label("Track mode preserves existing album values.");
            if p.pending.is_some() {
                ui.spinner();
                if ui.button("Cancel after active measurements").clicked() {
                    p.stop.store(true, Ordering::Release);
                }
                if p.stop.load(Ordering::Acquire) {
                    ui.label("Cancelling…");
                }
            } else if ui.button("Analyze and preview tags").clicked() {
                let files = self
                    .songs
                    .iter()
                    .filter(|s| p.scope.includes(s, self.browser.focus.as_ref()))
                    .cloned()
                    .collect();
                let album = p.album;
                let grouped = p.grouped;
                p.stop = Arc::default();
                let stop = p.stop.clone();
                let workers = p.workers;
                let (tx, rx) = channel();
                p.pending = Some(rx);
                p.status.clear();
                std::thread::spawn(move || {
                    let _ = tx.send(analyze_parallel(files, album, grouped, workers, &stop));
                });
            }
            ui.label(&p.status);
            if ui.button("Close").clicked() {
                p.stop.store(true, Ordering::Release);
                p.open = false;
                p.pending = None;
            }
        });
    }
}

#[test]
fn independent_albums_and_cancel() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut files = Vec::new();
    for (album, vol) in [("Soft", "0.1"), ("Loud", "1")] {
        let path = root.path().join(format!("{album}.flac"));
        assert!(Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=duration=1",
                "-af",
                &format!("volume={vol}"),
                "-metadata",
                &format!("album={album}")
            ])
            .arg(&path)
            .status()?
            .success());
        files.push(read(&path)?);
    }
    assert!(analyze_parallel(files.clone(), true, true, 2, &AtomicBool::new(true)).is_err());
    let jobs = analyze_parallel(files, true, true, 2, &AtomicBool::new(false))?;
    assert_ne!(jobs[0].tags[76], jobs[1].tags[76]);
    for j in jobs {
        assert_eq!(j.tags[74], j.tags[76]);
    }
    Ok(())
}
