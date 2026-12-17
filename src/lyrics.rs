use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    artist_name: String,
    track_name: String,
    #[serde(default)]
    album_name: Option<String>,
    duration: Option<f64>,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
}
impl Match {
    fn label(&self) -> String {
        let sec = self.duration.unwrap_or_default().round() as u64;
        format!(
            "{} — {}   •   {}   •   {}:{:02}{}",
            self.artist_name,
            self.track_name,
            self.album_name.as_deref().unwrap_or_default(),
            sec / 60,
            sec % 60,
            if self.synced_lyrics.is_some() {
                "   •   LRC"
            } else {
                ""
            }
        )
    }
}
fn parse(data: &[u8]) -> Result<Vec<Match>> {
    let mut matches: Vec<Match> = serde_json::from_slice(data)?;
    for m in &mut matches {
        for text in [&mut m.synced_lyrics, &mut m.plain_lyrics] {
            if text.as_ref().is_some_and(|v| v.trim().is_empty()) {
                *text = None
            }
        }
    }
    matches.retain(|m| m.plain_lyrics.is_some() || m.synced_lyrics.is_some());
    ensure!(
        !matches.is_empty(),
        "No lyrics found. Try another artist or title."
    );
    Ok(matches)
}
fn search(query: &str) -> Result<Vec<Match>> {
    parse(&online::fetch(
        "https://lrclib.net/api/search",
        Some(&format!("q={}", query.trim())),
    )?)
}
#[derive(Default)]
pub struct Lookup {
    timing: Timing,
    audio: PathBuf,
    query: String,
    artist: String,
    title: String,
    album: String,
    seconds: u64,
    path: PathBuf,
    pending: Option<Receiver<Result<Vec<Match>>>>,
    matches: Vec<Match>,
    index: usize,
    message: String,
}
impl Lookup {
    pub fn init(&mut self, s: &Song) {
        self.artist = s.tags[0].trim().to_lowercase();
        self.title = s.tags[1].trim().to_lowercase();
        self.album = s.tags[2].trim().to_lowercase();
        self.seconds = s.secs;
        self.audio = s.path.clone();
        self.path = s.path.with_extension("lrc");
        self.query = if s.tags[1].is_empty() {
            s.path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        } else {
            format!("{} {}", s.tags[0], s.tags[1])
        };
    }
    pub fn timed(&self) -> &[(i64, String)] {
        &self.timing.cues
    }
    fn rank(&self, m: &Match) -> (bool, bool, bool, u64, bool) {
        let distance = m
            .duration
            .map(|d| self.seconds.abs_diff(d.round() as u64))
            .unwrap_or(u64::MAX);
        (
            m.track_name.trim().to_lowercase() != self.title,
            m.artist_name.trim().to_lowercase() != self.artist,
            !self.album.is_empty()
                && m.album_name
                    .as_deref()
                    .unwrap_or_default()
                    .trim()
                    .to_lowercase()
                    != self.album,
            distance,
            m.synced_lyrics.is_none(),
        )
    }
    pub fn show(&mut self, ui: &mut Ui, lyrics: &mut String, enabled: &mut bool) {
        if let Some(Ok(result)) = self.pending.as_ref().map(|rx| rx.try_recv()) {
            self.pending = None;
            match result {
                Ok(mut list) => {
                    list.sort_by_cached_key(|m| self.rank(m));
                    self.matches = list;
                }
                Err(e) => self.message = e.to_string(),
            }
        }
        ui.horizontal(|ui| {
            ui.label("LRCLIB");
            ui.add(
                TextEdit::singleline(&mut self.query)
                    .hint_text("Artist and song title")
                    .desired_width(290.),
            );
            if ui
                .add_enabled(
                    self.pending.is_none() && !self.query.trim().is_empty(),
                    Button::new("Find lyrics"),
                )
                .on_hover_text("Send this search text to lrclib.net")
                .clicked()
            {
                let q = self.query.clone();
                let ctx = ui.ctx().clone();
                let (tx, rx) = channel();
                self.pending = Some(rx);
                self.index = 0;
                self.matches.clear();
                self.message.clear();
                std::thread::spawn(move || {
                    let _ = tx.send(search(&q));
                    ctx.request_repaint();
                });
            }
            if self.pending.is_some() {
                ui.spinner();
            }
            ui.small("Search sends the text above to lrclib.net.");
        });
        if !self.matches.is_empty() {
            ui.horizontal(|ui| {
                ComboBox::from_id_salt("lyric_match")
                    .width(390.)
                    .truncate()
                    .selected_text(self.matches[self.index].label())
                    .show_ui(ui, |ui| {
                        for (i, m) in self.matches.iter().enumerate() {
                            ui.selectable_value(&mut self.index, i, m.label());
                        }
                    });
                let m = &self.matches[self.index];
                if ui
                    .add_enabled(m.synced_lyrics.is_some(), Button::new("Edit timing"))
                    .clicked()
                {
                    self.timing.source = m.synced_lyrics.clone().unwrap();
                    self.timing.offset = 0;
                    self.timing.parse();
                }
                if ui
                    .add_enabled(m.plain_lyrics.is_some(), Button::new("Use lyrics"))
                    .clicked()
                {
                    *lyrics = m.plain_lyrics.clone().unwrap();
                    *enabled = true;
                    self.message = "Lyrics staged. Apply to write the file.".into();
                }
                if ui
                    .add_enabled(m.synced_lyrics.is_some(), Button::new("Save timed .lrc"))
                    .on_hover_text(self.path.display().to_string())
                    .clicked()
                {
                    self.message = match save_lrc(&self.path, m.synced_lyrics.as_deref().unwrap()) {
                        Ok(()) => format!("Saved {}", self.path.display()),
                        Err(e) => e.to_string(),
                    };
                }
            });
            let m = &self.matches[self.index];
            if self.seconds > 0 && self.rank(m).3 > 3 {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "Check the recording length before using karaoke timing.",
                );
            }
            ui.add(
                Label::new(
                    m.synced_lyrics
                        .as_ref()
                        .or(m.plain_lyrics.as_ref())
                        .unwrap()
                        .lines()
                        .take(2)
                        .collect::<Vec<_>>()
                        .join("   "),
                )
                .truncate(),
            );
        }
        ui.separator();
        self.timing.show(ui, &self.audio, &self.path);
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
    }
}
fn save_lrc(path: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("Missing folder")?)?;
    tmp.write_all(text.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rank_recordings() -> Result<()> {
        let list=parse(br#"[{"artistName":"Band","trackName":"Hit (Live)","duration":200,"plainLyrics":"a"},{"artistName":"Band","trackName":"Hit","duration":210,"plainLyrics":"b"},{"artistName":"Band","trackName":"Hit","duration":200,"syncedLyrics":"c"}]"#)?;
        let lookup = Lookup {
            artist: "band".into(),
            title: "hit".into(),
            seconds: 200,
            ..Default::default()
        };
        assert!(lookup.rank(&list[2]) < lookup.rank(&list[1]));
        assert!(lookup.rank(&list[1]) < lookup.rank(&list[0]));
        Ok(())
    }
    #[test]
    fn timed_sidecar() -> Result<()> {
        let list=parse(br#"[{"artistName":"A","trackName":"Song","syncedLyrics":"[00:02.00]test","plainLyrics":"test"},{"artistName":"A","trackName":"Instrumental","plainLyrics":" "}]"#)?;
        assert_eq!(list.len(), 1);
        let tmp = tempfile::tempdir()?;
        let p = tmp.path().join("audio.lrc");
        save_lrc(&p, list[0].synced_lyrics.as_ref().unwrap())?;
        assert!(save_lrc(&p, "different").is_err());
        assert_eq!(fs::read_to_string(p)?, "[00:02.00]test");
        Ok(())
    }
    #[test]
    #[ignore]
    fn live_lyrics() -> Result<()> {
        assert!(search("The Beatles Yesterday")?
            .iter()
            .any(|m| m.synced_lyrics.is_some()));
        Ok(())
    }
}

#[derive(Default)]
struct Timing {
    source: String,
    offset: i64,
    cues: Vec<(i64, String)>,
    output: String,
    error: String,
    elapsed: i64,
    started: Option<std::time::Instant>,
    player: media::Player,
}

fn timeline(text: &str, shift: i64) -> Result<(Vec<(i64, String)>, String)> {
    ensure!(text.len() <= 1_000_000, "LRC too large");
    let stamp = regex::Regex::new(r"^\[(\d{1,5}):([0-5]\d)(?:[.:](\d{1,3}))?\]")?;
    let mut cues = Vec::new();
    let mut output = String::new();
    let mut expanded = 0usize;
    let mut offset = 0;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let mut rest = line;
        if let Some(num) = line
            .strip_prefix("[offset:")
            .and_then(|s| s.strip_suffix(']'))
        {
            offset = num.trim().parse::<i32>()? as i64;
        }
        let mut times = vec![];
        while let Some(m) = stamp.captures(rest) {
            let part = m.get(3).map_or("", |v| v.as_str());
            let ms = format!("{part:0<3}").parse::<i64>()?;
            let t = m[1].parse::<i64>()? * 60000 + m[2].parse::<i64>()? * 1000 + ms + shift;
            ensure!(
                (0..6_000_000_000).contains(&t),
                "Offset moves a cue outside the timeline"
            );
            times.push(t);
            output += &format!("[{:02}:{:02}.{:03}]", t / 60000, t / 1000 % 60, t % 1000);
            rest = &rest[m[0].len()..];
        }
        ensure!(
            !rest.starts_with('[') || !rest.as_bytes().get(1).is_some_and(u8::is_ascii_digit),
            "Invalid timestamp in {rest}"
        );
        expanded = expanded.saturating_add(times.len().saturating_mul(rest.len()));
        ensure!(
            expanded <= 4_000_000 && cues.len() + times.len() <= 20000,
            "Too many repeated cues"
        );
        for t in times {
            cues.push((t, rest.to_string()));
        }
        output.push_str(rest);
        output.push('\n');
    }
    ensure!(
        !cues.is_empty(),
        "Enter timestamps such as [00:12.50] before each line"
    );
    for (t, _) in &mut cues {
        *t -= offset;
    }
    cues.sort_by_key(|v| v.0);
    Ok((cues, output))
}
impl Timing {
    fn parse(&mut self) {
        self.error.clear();
        self.output.clear();
        self.cues.clear();
        match timeline(&self.source, self.offset) {
            Ok((c, o)) => {
                self.cues = c;
                self.output = o;
            }
            Err(e) => self.error = e.to_string(),
        }
    }
    fn show(&mut self, ui: &mut Ui, audio: &Path, path: &Path) {
        self.player.poll(ui.ctx());
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Open matching LRC").clicked() {
                match read_lrc(path) {
                    Ok(text) => {
                        self.source = text;
                        self.offset = 0;
                        changed = true;
                    }
                    Err(e) => self.error = e.to_string(),
                }
            }
            if mp3(audio) && ui.button("Open GrooveTag SYLT").clicked() {
                match timed_text(audio) {
                    Ok(text) => {
                        self.source = text;
                        self.offset = 0;
                        changed = true;
                    }
                    Err(e) => self.error = e.to_string(),
                }
            }
            ui.label("Shift (ms, positive = later)");
            changed |= ui
                .add(DragValue::new(&mut self.offset).range(-600000..=600000))
                .changed();
            if ui.button("Play from start").clicked() {
                self.started = None;
                self.elapsed = 0;
                match self.player.start_lyrics(audio) {
                    Ok(()) => self.started = Some(std::time::Instant::now()),
                    Err(e) => self.error = e.to_string(),
                }
            }
            if ui.button("Stop").clicked() {
                self.player.stop();
                self.started = None;
            }
        });
        if let Some(start) = self.started {
            if self.player.running() {
                self.elapsed = start.elapsed().as_millis() as i64;
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(50));
            } else {
                self.started = None;
            }
        }
        if changed {
            self.parse();
        }
        ui.columns(2, |cols| {
            cols[0].strong("Edit timestamps and lyrics");
            ScrollArea::vertical()
                .id_salt("lrc-source")
                .max_height(175.)
                .show(&mut cols[0], |ui| {
                    if ui
                        .add(
                            TextEdit::multiline(&mut self.source)
                                .desired_rows(8)
                                .desired_width(ui.available_width())
                                .hint_text("[00:01.00] First line"),
                        )
                        .changed()
                    {
                        self.parse();
                    }
                });
            cols[1].strong(format!(
                "Preview   {:02}:{:02}.{:03}",
                self.elapsed / 60000,
                self.elapsed / 1000 % 60,
                self.elapsed % 1000
            ));
            let active = self.cues.partition_point(|(ms, _)| *ms <= self.elapsed);
            ScrollArea::vertical()
                .id_salt("timed-preview")
                .max_height(175.)
                .show(&mut cols[1], |ui| {
                    for (i, (ms, line)) in self.cues.iter().enumerate() {
                        let on = i + 1 == active;
                        let r = ui
                            .selectable_label(on, format!("{:>7.2}   {line}", *ms as f64 / 1000.));
                        if r.clicked() {
                            self.player.stop();
                            self.started = None;
                            self.elapsed = *ms;
                        }
                        if on && self.started.is_some() {
                            r.scroll_to_me(Some(Align::Center));
                        }
                    }
                });
        });
        let dest = if path.exists() {
            path.with_extension("edited.lrc")
        } else {
            path.to_owned()
        };
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.output.is_empty(), Button::new("Save timed copy"))
                .clicked()
            {
                self.error = match save_lrc(&dest, &self.output) {
                    Ok(()) => "Saved timed lyrics".into(),
                    Err(e) => e.to_string(),
                };
            }
            ui.label(dest.display().to_string());
        });
        ui.label(&self.error);
    }
}
fn read_lrc(path: &Path) -> Result<String> {
    let m = path.symlink_metadata()?;
    ensure!(
        m.is_file() && m.len() <= 1_000_000,
        "Choose a regular LRC under 1 MB"
    );
    Ok(fs::read_to_string(path)?)
}

#[derive(Default)]
pub struct Batch {
    pub open: bool,
    rx: Option<Receiver<(PathBuf, Result<Match>)>>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    results: Vec<(PathBuf, Result<Match>, bool)>,
    total: usize,
    detail: usize,
    status: String,
}
impl App {
    pub fn batch_lyrics(&mut self, ctx: &eg::Context) {
        let b = &mut self.batch_lrc;
        if !b.open {
            return;
        }
        if let Some(rx) = &b.rx {
            while let Ok((p, r)) = rx.try_recv() {
                b.results.push((p, r, false));
            }
            if b.results.len() == b.total {
                b.rx = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
        dialog(
            ctx,
            "lrc-batch",
            "Find timed lyrics for checked tracks".into(),
            |ui| {
                ui.set_width((ctx.screen_rect().width() - 80.).min(920.));
                let count = self.songs.iter().filter(|s| s.selected).count();
                ui.label(format!("{count} checked • Sends artist and title to LRCLIB. Review each match before saving new .lrc files."));
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            count > 0 && b.rx.is_none(),
                            Button::new("Search checked tracks"),
                        )
                        .clicked()
                    {
                        let songs: Vec<_> =
                            self.songs.iter().filter(|s| s.selected).cloned().collect();
                        let (tx, rx) = channel();
                        b.cancel = Default::default();
                        let cancel = b.cancel.clone();
                        b.rx = Some(rx);
                        b.total = songs.len();
                        b.results.clear();
                        b.detail = 0;
                        b.status.clear();
                        std::thread::spawn(move || {
                            let mut seen = std::collections::HashSet::new();
                            for s in songs {
                                if cancel.load(std::sync::atomic::Ordering::Acquire) {
                                    break;
                                }
                                let mut lookup = Lookup::default();
                                lookup.init(&s);
                                let result = (|| {
                                    ensure!(
                                        seen.insert(lookup.path.clone())
                                            && !lookup.path.try_exists()?,
                                        "Existing or duplicate LRC path"
                                    );
                                    ensure!(
                                        !lookup.artist.is_empty() && !lookup.title.is_empty(),
                                        "Missing artist or title"
                                    );
                                    let list = search(&lookup.query)?;
                                    list.into_iter()
                                        .filter(|m| {
                                            let r = lookup.rank(m);
                                            !r.0 && !r.1
                                                && r.3 <= 3
                                                && m.synced_lyrics
                                                    .as_ref()
                                                    .is_some_and(|v| timeline(v, 0).is_ok())
                                        })
                                        .min_by_key(|m| lookup.rank(m))
                                        .context("No timed match within 3 seconds")
                                })();
                                if tx.send((s.path, result)).is_err() {
                                    break;
                                }
                                std::thread::sleep(std::time::Duration::from_millis(350));
                            }
                        });
                    }
                    if b.rx.is_some() && ui.button("Stop").clicked() {
                        b.cancel.store(true, std::sync::atomic::Ordering::Release);
                        b.rx = None;
                    }
                    ui.label(format!("{} / {}", b.results.len(), b.total));
                    if ui.button("Close").clicked() {
                        b.cancel.store(true, std::sync::atomic::Ordering::Release);
                        *b = Default::default();
                    }
                });
                ScrollArea::vertical().max_height(205.).show(ui, |ui| {
                    for (i, (path, result, checked)) in b.results.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add_enabled(result.is_ok(), Checkbox::new(checked, ""));
                            let name = path.strip_prefix(&self.root).unwrap_or(path).display();
                            let label = match result {
                                Ok(m) => m.label(),
                                Err(e) => e.to_string(),
                            };
                            if ui
                                .add(
                                    Button::new(format!("{name}   •   {label}"))
                                        .selected(i == b.detail)
                                        .truncate(),
                                )
                                .clicked()
                            {
                                b.detail = i;
                            }
                        });
                    }
                });
                if let Some((_, Ok(m), _)) = b.results.get(b.detail) {
                    ScrollArea::vertical()
                        .id_salt("words")
                        .max_height(130.)
                        .show(ui, |ui| {
                            ui.label(m.synced_lyrics.as_deref().unwrap_or_default());
                        });
                }
                let n = b.results.iter().filter(|v| v.2).count();
                if ui
                    .add_enabled(
                        n > 0 && b.rx.is_none(),
                        Button::new(format!("Save {n} selected LRC files")),
                    )
                    .clicked()
                {
                    let mut done = 0;
                    for (path, result, checked) in &mut b.results {
                        if !*checked {
                            continue;
                        }
                        let Ok(m) = result else { continue };
                        let r = save_lrc(
                            &path.with_extension("lrc"),
                            m.synced_lyrics.as_deref().unwrap(),
                        );
                        *checked = false;
                        *result = match r {
                            Ok(()) => {
                                done += 1;
                                Err(anyhow::anyhow!("Saved"))
                            }
                            Err(e) => Err(e),
                        };
                    }
                    b.status =
                        format!("Saved {done} of {n}. Existing files are never overwritten.");
                }
                ui.label(&b.status);
            },
        );
    }
}
#[test]
fn lrc_unicode_and_offset() -> Result<()> {
    let (lines, out) = timeline(
        "[ar:Björk]\n[offset:100]\n[00:10.25][00:12.003]雪\n[00:01]Hello",
        200,
    )?;
    assert_eq!(
        lines,
        [
            (1100, "Hello".into()),
            (10350, "雪".into()),
            (12103, "雪".into())
        ]
    );
    assert_eq!(timeline(&out, 0)?.0, lines);
    assert!(timeline("[00:60.00]invalid", 0).is_err());
    assert!(timeline("[00:00.01]early", -50).is_err());
    Ok(())
}
