use super::*;
use std::process::Command;
#[derive(Default)]
pub struct Panel {
    pub open: bool,
    album: bool,
    pending: Option<Receiver<Result<Vec<Job>>>>,
    status: String,
}
fn measure(files: &[Song]) -> Result<[String; 2]> {
    ensure!(!files.is_empty(), "Check tracks first");
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-nostdin", "-hide_banner", "-nostats", "-xerror"]);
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
pub(crate) fn analyze(files: Vec<Song>, album: bool) -> Result<Vec<Job>> {
    ensure!(!files.is_empty(), "Check one or more tracks");
    for s in &files {
        let info = convert::probe(&s.path)?;
        ensure!(
            matches!(info.codec.as_str(), "flac" | "mp3") && info.channels <= 2,
            "Select mono or stereo FLAC or MP3 files"
        );
    }
    let group = if album { Some(measure(&files)?) } else { None };
    let mut list = Vec::new();
    for song in files {
        let mut tags = song.tags.clone();
        let [gain, peak] = measure(std::slice::from_ref(&song))?;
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
            ui.checkbox(&mut p.album, "Also treat all checked files as one album");
            ui.label("Track mode preserves existing album values.");
            if p.pending.is_some() {
                ui.spinner();
                ui.label("Measuring loudness and peaks…");
            } else if ui.button("Analyze and preview tags").clicked() {
                let files = self.songs.iter().filter(|s| s.selected).cloned().collect();
                let album = p.album;
                let (tx, rx) = channel();
                p.pending = Some(rx);
                p.status.clear();
                std::thread::spawn(move || {
                    let _ = tx.send(analyze(files, album));
                });
            }
            ui.label(&p.status);
            if ui.button("Close").clicked() {
                p.open = false;
                p.pending = None;
            }
        });
    }
}
