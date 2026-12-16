use super::*;
use serde_json::Value;
use std::{
    collections::HashMap,
    io::Write,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

#[derive(Default, Clone)]
struct Hit {
    values: [String; 3],
    source: String,
    mbid: String,
    score: f64,
}
struct Row {
    index: usize,
    hits: Vec<Hit>,
    choice: Option<usize>,
    message: String,
}
#[derive(Default)]
pub struct Panel {
    pub open: bool,
    online: bool,
    consent: bool,
    key: String,
    replace: bool,
    rows: Vec<Row>,
    status: String,
    rx: Option<Receiver<Event>>,
    stop: Arc<AtomicBool>,
}
enum Event {
    Progress(String),
    Match(Row),
    Done,
}
fn acoustic(v: &Value) -> Result<Vec<Hit>> {
    ensure!(
        v["status"] == "ok",
        "AcoustID rejected request • check application key"
    );
    let mut list = vec![];
    for result in v["results"]
        .as_array()
        .context("Missing AcoustID results")?
    {
        let score = result["score"].as_f64().unwrap_or_default();
        for r in result["recordings"].as_array().into_iter().flatten() {
            let Some(title) = r["title"].as_str().filter(|t| !t.trim().is_empty()) else {
                continue;
            };
            let artist = r["artists"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|a| {
                    format!(
                        "{}{}",
                        a["name"].as_str().unwrap_or_default(),
                        a["joinphrase"].as_str().unwrap_or_default()
                    )
                })
                .collect::<String>();
            let id = r["id"].as_str().unwrap_or_default();
            let albums: Vec<_> = r["releasegroups"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|g| g["title"].as_str())
                .collect();
            for album in if albums.is_empty() { vec![""] } else { albums } {
                list.push(Hit {
                    values: [artist.clone(), title.into(), album.into()],
                    source: format!("AcoustID {:.0}%", score * 100.),
                    score,
                    mbid: if id.len() == 36
                        && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
                    {
                        id.into()
                    } else {
                        String::new()
                    },
                });
            }
        }
    }
    list.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut seen = std::collections::HashSet::new();
    list.retain(|h| seen.insert((h.values.clone(), h.mbid.clone())));
    Ok(list)
}
fn fingerprint(path: &Path) -> Result<String> {
    let out = convert::ffmpeg(path)
        .args([
            "-t",
            "120",
            "-ac",
            "1",
            "-ar",
            "11025",
            "-f",
            "chromaprint",
            "-fp_format",
            "base64",
            "pipe:1",
        ])
        .output()?;
    ensure!(
        out.status.success() && out.stderr.is_empty(),
        "FFmpeg with Chromaprint required"
    );
    let fp = String::from_utf8(out.stdout)?.trim().to_string();
    ensure!(
        fp.len() > 12
            && fp
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_=".contains(&b)),
        "Insufficient fingerprint"
    );
    Ok(fp)
}
fn lookup(s: &Song, key: &str, stop: &AtomicBool) -> Result<Vec<Hit>> {
    ensure!(s.secs > 0, "No duration available");
    let fp = fingerprint(&s.path)?;
    std::thread::sleep(std::time::Duration::from_millis(400));
    ensure!(!stop.load(Ordering::Acquire), "Cancelled");
    let mut child = Command::new("curl")
        .args([
            "-q",
            "-fsS",
            "--proto",
            "=https",
            "--max-filesize",
            "6000000",
            "--max-time",
            "25",
            "--data-binary",
            "@-",
            "https://api.acoustid.org/v2/lookup",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    write!(
        child.stdin.take().unwrap(),
        "client={key}&duration={}&fingerprint={fp}&meta=recordings+releasegroups&format=json",
        s.secs
    )?;
    let out = child.wait_with_output()?;
    ensure!(
        out.status.success(),
        "AcoustID unavailable • check application key and connection"
    );
    acoustic(&serde_json::from_slice(&out.stdout)?)
}
fn local_matches(
    s: &Song,
    all: &[Song],
    cache: &mut HashMap<PathBuf, Vec<u32>>,
    stop: &AtomicBool,
) -> Result<Vec<Hit>> {
    let fp = protection::identify(&s.path)?;
    ensure!(fp.len() >= 64, "Too short for local matching");
    let mut hits = vec![];
    for other in all
        .iter()
        .filter(|x| !x.selected && !x.tags[1].trim().is_empty() && x.secs.abs_diff(s.secs) <= 2)
    {
        ensure!(!stop.load(Ordering::Acquire), "Cancelled");
        let candidate = cache
            .entry(other.path.clone())
            .or_insert_with(|| protection::identify(&other.path).unwrap_or_default());
        if protection::related(&fp, candidate) {
            hits.push(Hit {
                values: std::array::from_fn(|i| other.tags[i].clone()),
                source: format!("Local • {}", other.path.display()),
                ..Default::default()
            });
        }
    }
    Ok(hits)
}
fn jobs(rows: &[Row], songs: &[Song], replace: bool) -> Result<Vec<Job>> {
    let mut list = vec![];
    for r in rows {
        let Some(hit) = r.choice.and_then(|i| r.hits.get(i)) else {
            continue;
        };
        let song = songs.get(r.index).context("Track list changed")?;
        ensure!(song.selected, "Selection changed");
        let mut tags = song.tags.clone();
        for (i, v) in hit.values.iter().enumerate() {
            if !v.trim().is_empty() && (replace || tags[i].trim().is_empty()) {
                tags[i] = v.clone();
            }
        }
        if tags != song.tags {
            list.push(Job {
                song: song.clone(),
                tags,
                dest: song.path.clone(),
                target: None,
            });
        }
    }
    ensure!(!list.is_empty(), "Select a candidate with new tag values");
    Ok(list)
}
impl Panel {
    fn start(&mut self, songs: &[Song]) {
        let online = self.online;
        let key = if online {
            self.key.trim().to_owned()
        } else {
            String::new()
        };
        if online
            && (!self.consent
                || key.is_empty()
                || !key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)))
        {
            self.status = "Enter an AcoustID application key and allow this lookup".into();
            return;
        }
        let all = songs.to_vec();
        self.rows.clear();
        self.consent = false;
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.stop = Arc::default();
        let stop = self.stop.clone();
        std::thread::spawn(move || {
            let mut cache = HashMap::new();
            for (index, s) in all.iter().enumerate().filter(|(_, s)| s.selected) {
                if stop.load(Ordering::Acquire) {
                    break;
                }
                if tx
                    .send(Event::Progress(format!("Identifying {}", s.path.display())))
                    .is_err()
                {
                    return;
                }
                let result = if online {
                    lookup(s, &key, &stop)
                } else {
                    local_matches(s, &all, &mut cache, &stop)
                };
                if stop.load(Ordering::Acquire) {
                    break;
                }
                let (hits, message) = match result {
                    Ok(h) if h.is_empty() => (h, "No match".into()),
                    Ok(h) => (h, String::new()),
                    Err(e) => (vec![], e.to_string()),
                };
                if tx
                    .send(Event::Match(Row {
                        index,
                        hits,
                        choice: None,
                        message,
                    }))
                    .is_err()
                {
                    return;
                }
            }
            let _ = tx.send(Event::Done);
        });
    }
    fn poll(&mut self, ctx: &eg::Context) {
        let Some(rx) = &self.rx else { return };
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        loop {
            match rx.try_recv() {
                Ok(Event::Progress(line)) => self.status = line,
                Ok(Event::Match(row)) => self.rows.push(row),
                Ok(Event::Done) => {
                    self.rx = None;
                    self.status = if self.stop.load(Ordering::Relaxed) {
                        "Stopped".into()
                    } else {
                        format!(
                            "Matches for {} of {} tracks • select candidates to preview",
                            self.rows.iter().filter(|r| !r.hits.is_empty()).count(),
                            self.rows.len()
                        )
                    };
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    self.rx = None;
                    self.status = "Identification interrupted".into();
                    break;
                }
            }
        }
    }
}
impl App {
    pub fn open_identify(&mut self) {
        if self.scanning() {
            return;
        }
        self.recognition = Panel {
            open: true,
            key: std::env::var("GROOVETAG_ACOUSTID_KEY").unwrap_or_default(),
            ..Default::default()
        };
    }
    pub fn identify_dialog(&mut self, ctx: &eg::Context) {
        let p = &mut self.recognition;
        if !p.open {
            return;
        }
        p.poll(ctx);
        let busy = p.rx.is_some();
        let n = self.songs.iter().filter(|s| s.selected).count();
        let width = (ctx.screen_rect().width() - 90.).min(1030.);
        dialog(
            ctx,
            "identify",
            format!("Identify tracks • {n} checked files"),
            |ui| {
                ui.set_width(width);
                ui.add_enabled_ui(!busy, |ui| {
                    ui.horizontal(|ui| {
                        let previous = p.online;
                        ui.selectable_value(&mut p.online, false, "Local library");
                        ui.selectable_value(&mut p.online, true, "AcoustID + MusicBrainz");
                        if previous != p.online {
                            p.consent = false;
                            p.rows.clear();
                            p.status.clear();
                        }
                    });
                    if p.online {
                        ui.horizontal(|ui| {
                            ui.label("AcoustID application key");
                            ui.add(TextEdit::singleline(&mut p.key).password(true));
                            ui.hyperlink_to("Register application", "https://acoustid.org/new-application");
                        });
                        ui.checkbox(&mut p.consent, "Allow sending fingerprints and durations for these checked files to AcoustID for this search.");
                    } else {
                        ui.label("Compare checked tracks to unchecked, titled files in this library by local audio fingerprint. Include subfolders to search more albums.");
                    }
                    if n == 0 {
                        ui.label("Check files in the main list before opening F10.");
                    }
                    ui.horizontal(|ui|{
                        if ui.add_enabled(n > 0 && (!p.online || p.consent), Button::new("Identify checked files")).clicked() {
                            p.start(&self.songs);
                        }
                        if !p.rows.is_empty() {
                            if ui.button("Select single matches").on_hover_text("Choose only rows with exactly one candidate. Review each suggestion.").clicked(){
                                for r in &mut p.rows { if r.hits.len()==1 { r.choice=Some(0); } }
                            }
                            if ui.button("Skip all").clicked(){
                                for r in &mut p.rows { r.choice=None; }
                            }
                        }
                    });
                });
                if busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        if ui.button("Stop").clicked() {
                            p.stop.store(true, Ordering::Release);
                        }
                    });
                }
                ui.label(&p.status);
                ui.separator();
                ScrollArea::vertical()
                    .max_height(ctx.screen_rect().height() * 0.45)
                    .show(ui, |ui| {
                        for r in &mut p.rows {
                            let song = &self.songs[r.index];
                            ui.horizontal(|ui| {
                                self.player.preview(ui, &song.path);
                                ui.strong(
                                    song.path.file_name().unwrap_or_default().to_string_lossy(),
                                );
                                ui.label(&r.message);
                            });
                            if !r.hits.is_empty() {
                                ui.radio_value(&mut r.choice, None, "Skip this file");
                                for (i, h) in r.hits.iter().enumerate() {
                                    ui.horizontal_wrapped(|ui| {
                                        let [artist, title, album] = &h.values;
                                        ui.radio_value(
                                            &mut r.choice,
                                            Some(i),
                                            format!("{artist} — {title} • {album}"),
                                        );
                                        ui.add(Label::new(&h.source).truncate())
                                            .on_hover_text(&h.source);
                                        if !h.mbid.is_empty() {
                                            ui.hyperlink_to(
                                                "MusicBrainz",
                                                format!(
                                                    "https://musicbrainz.org/recording/{}",
                                                    h.mbid
                                                ),
                                            );
                                        }
                                    });
                                }
                            }
                            ui.separator();
                        }
                    });
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut p.replace,
                        "Replace populated artist, title and album fields",
                    );
                    if ui
                        .add_enabled(!busy && !p.rows.is_empty(), Button::new("Preview tags"))
                        .clicked()
                    {
                        let result = (|| -> Result<Vec<Job>> {
                            ensure!(self.cover.is_none(), "Reset queued artwork first");
                            let list = jobs(&p.rows, &self.songs, p.replace)?;
                            validate(&self.root, &list)?;
                            Ok(list)
                        })();
                        match result {
                            Ok(list) => {
                                self.jobs = list;
                                p.open = false;
                                p.key.clear()
                            }
                            Err(e) => p.status = e.to_string(),
                        }
                    }
                    if ui.button("Close").clicked() {
                        p.stop.store(true, Ordering::Release);
                        p.open = false;
                        p.key.clear();
                    }
                });
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn acoustid_candidates_and_consent() -> Result<()> {
        let data = serde_json::json!({"status":"ok","results":[{"score":0.65,"recordings":[{"title":"Alternative"}]},{"score":0.98,"recordings":[{"title":"Été","artists":[{"name":"A","joinphrase":" & "},{"name":"B"}],"releasegroups":[{"title":"Studio"},{"title":"Live"}]}]}]});
        let h = acoustic(&data)?;
        assert_eq!(h.len(), 3);
        assert_eq!(h[0].values, ["A & B", "Été", "Studio"]);
        assert_eq!(h[1].values[2], "Live");
        assert_eq!(h[2].values[1], "Alternative");
        assert!(acoustic(&serde_json::json!({"status":"error"})).is_err());
        let mut p = Panel {
            online: true,
            key: "example".into(),
            ..Default::default()
        };
        p.start(&[]);
        assert!(p.rx.is_none());
        Ok(())
    }
    #[test]
    fn identify_and_review() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let src = root.join("record.flac");
        let dest = root.join("unknown.mp3");
        ensure!(
            Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "aevalsrc=0.35*sin(2*PI*(300+100*sin(t*2))*t)+0.15*sin(2*PI*450*t):d=20",
                    "-metadata",
                    "artist=A",
                    "-metadata",
                    "album=B",
                    "-metadata",
                    "title=C"
                ])
                .arg(&src)
                .status()?
                .success(),
            "fixture"
        );
        ensure!(
            Command::new("ffmpeg")
                .args(["-v", "error", "-i"])
                .arg(&src)
                .args([
                    "-map_metadata",
                    "-1",
                    "-metadata",
                    "artist=Kept",
                    "-q:a",
                    "0"
                ])
                .arg(&dest)
                .status()?
                .success(),
            "convert"
        );
        let mut songs = vec![read(&dest)?, read(&src)?];
        songs[0].selected = true;
        let mut row = Row {
            index: 0,
            choice: None,
            hits: vec![Hit {
                values: ["A".into(), "C".into(), "B".into()],
                ..Default::default()
            }],
            message: String::new(),
        };
        if protection::identify(&src).is_ok() {
            ensure!(!fingerprint(&dest)?.is_empty(), "fingerprint");
            row.hits = local_matches(
                &songs[0],
                &songs,
                &mut HashMap::new(),
                &AtomicBool::new(false),
            )?;
            assert_eq!(row.hits.len(), 1);
        }
        let mut rows = [row];
        assert!(jobs(&rows, &songs, false).is_err());
        rows[0].choice = Some(0);
        let list = jobs(&rows, &songs, false)?;
        assert_eq!(list[0].tags[..3], ["Kept", "C", "B"]);
        assert_eq!(jobs(&rows, &songs, true)?[0].tags[0], "A");
        assert!(read(&dest)?.tags[1].is_empty());
        let undo = apply(root, &list[0], None)?;
        assert_eq!(read(&dest)?.tags[..3], ["Kept", "C", "B"]);
        undo.restore()?;
        assert!(read(&dest)?.tags[1].is_empty());
        Ok(())
    }
}
