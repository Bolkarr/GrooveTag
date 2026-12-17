use super::*;
use std::process::{Child, Command, Stdio};
#[derive(Default)]
pub struct Player {
    pub open: bool,
    child: Option<Child>,
    paused: bool,
    queue: Vec<PathBuf>,
    index: usize,
    input: String,
    output: String,
    notice: String,
    info: String,
    loss: bool,
}
impl Drop for Player {
    fn drop(&mut self) {
        self.stop()
    }
}
fn playlist(data: &str, dir: &Path, songs: &[Song], undo: &[Undo]) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for line in data
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
    {
        let mut p = dir.join(line);
        if !p.exists() {
            if let Some(u) = undo.iter().find(|u| u.origin() == p) {
                p = u.destination().into();
            }
        }
        let path = p
            .canonicalize()
            .with_context(|| format!("Missing track {line}"))?;
        ensure!(
            songs.iter().any(|s| s.path == path),
            "Outside the scanned library — {line}"
        );
        paths.push(path);
    }
    ensure!(!paths.is_empty(), "Empty playlist");
    Ok(paths)
}
fn encode(queue: &[PathBuf]) -> Result<String> {
    ensure!(!queue.is_empty(), "Load a playlist or queue tracks first");
    let mut s = String::from("#EXTM3U\n");
    for path in queue {
        let text = path.to_str().context("Non-UTF8 path")?;
        ensure!(
            path.is_absolute() && !text.contains(['\r', '\n']),
            "Invalid playlist path"
        );
        s += text;
        s.push('\n');
    }
    Ok(s)
}
fn info(path: &Path) -> String {
    if !mp3(path) {
        return format!(
            "{} • {}",
            path.extension().unwrap_or_default().to_string_lossy(),
            path.display()
        );
    }
    let v = id3::Tag::read_from_path(path)
        .map(|t| format!("{:?}", t.version()))
        .unwrap_or_else(|_| "No readable ID3v2".into());
    format!(
        "{v} {} • {}",
        if id3::v1::Tag::read_from_path(path).is_ok() {
            "+ ID3v1"
        } else {
            ""
        },
        path.display()
    )
}
impl Player {
    pub fn start_lyrics(&mut self, path: &Path) -> Result<()> {
        self.queue = vec![path.to_owned()];
        self.play(0);
        ensure!(self.running(), "{}", self.notice);
        Ok(())
    }
    pub fn running(&self) -> bool {
        self.child.is_some()
    }
    pub(crate) fn stop(&mut self) {
        self.paused = false;
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
    fn play(&mut self, i: usize) {
        self.stop();
        let Some(p) = self.queue.get(i) else {
            self.notice = "Queue is empty or finished".into();
            return;
        };
        self.index = i;
        match Command::new("ffplay")
            .args([
                "-v",
                "error",
                "-nodisp",
                "-autoexit",
                "-protocol_whitelist",
                "file",
                "-i",
            ])
            .arg(p)
            .stdin(Stdio::null())
            .spawn()
        {
            Ok(c) => {
                self.child = Some(c);
                self.notice = format!("Playing {}", p.display());
            }
            Err(e) => self.notice = format!("Install ffplay — {e}"),
        }
    }
    pub fn poll(&mut self, ctx: &eg::Context) {
        if let Some(c) = &mut self.child {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
            match c.try_wait() {
                Ok(None) => {}
                Ok(Some(s)) if s.success() => {
                    self.child = None;
                    self.play(self.index + 1)
                }
                _ => {
                    self.stop();
                    self.notice = "Playback failed — check audio device and file".into();
                }
            }
        }
    }
    fn pause(&mut self) -> Result<()> {
        use rustix::process::{kill_process, Pid, Signal};
        let child = self.child.as_mut().context("Play a track first")?;
        ensure!(child.try_wait()?.is_none(), "Playback ended");
        let pid = Pid::from_raw(child.id() as i32).context("Invalid player")?;
        kill_process(
            pid,
            if self.paused {
                Signal::CONT
            } else {
                Signal::STOP
            },
        )?;
        self.paused = !self.paused;
        Ok(())
    }
    pub fn controls(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.button("Previous").clicked() {
                self.play(self.index.saturating_sub(1))
            }
            if ui.button("Play").clicked() {
                self.play(self.index)
            }
            if ui
                .add_enabled(
                    self.child.is_some(),
                    Button::new(if self.paused { "Resume" } else { "Pause" }),
                )
                .clicked()
            {
                if let Err(e) = self.pause() {
                    self.notice = e.to_string();
                }
            }
            if ui.button("Stop").clicked() {
                self.stop();
                self.notice = "Stopped".into();
            }
            if ui.button("Next").clicked() {
                self.play(self.index + 1)
            }
        });
    }
    pub fn preview(&mut self, ui: &mut Ui, path: &Path) {
        let playing = self.child.is_some() && self.queue.get(self.index).is_some_and(|p| p == path);
        if ui
            .small_button(if playing { "Stop" } else { "Play" })
            .clicked()
        {
            if playing {
                self.stop()
            } else {
                self.queue = vec![path.to_owned()];
                self.play(0);
            }
        }
    }
}
impl App {
    pub fn transport(&mut self, ui: &mut Ui) {
        let prev = ui.button("Previous").clicked();
        let play = ui.button("Play").clicked();
        if ui
            .add_enabled(
                self.player.child.is_some(),
                Button::new(if self.player.paused {
                    "Resume"
                } else {
                    "Pause"
                })
                .min_size(vec2(58., 20.)),
            )
            .clicked()
        {
            if let Err(e) = self.player.pause() {
                self.status = e.to_string();
            }
        }
        if ui.button("Stop").clicked() {
            self.player.stop();
            self.player.notice.clear();
        }
        let next = ui.button("Next").clicked();
        if prev || play || next {
            let paths: Vec<_> = self
                .rows()
                .into_iter()
                .map(|i| self.songs[i].path.clone())
                .collect();
            let active = self
                .player
                .queue
                .get(self.player.index)
                .filter(|_| !play && self.player.child.is_some());
            let focus = active.or(self.browser.focus.as_ref());
            let i = paths
                .iter()
                .position(|p| Some(p) == focus)
                .or_else(|| {
                    self.songs
                        .iter()
                        .find(|s| s.selected)
                        .and_then(|s| paths.iter().position(|p| p == &s.path))
                })
                .unwrap_or(0);
            self.player.queue = paths;
            self.player.play(if prev {
                i.saturating_sub(1)
            } else if next {
                i + 1
            } else {
                i
            });
        }
    }
    pub fn playing_status(&self, ui: &mut Ui) {
        if let Some(path) = self
            .player
            .queue
            .get(self.player.index)
            .filter(|_| self.player.child.is_some())
        {
            ui.add_sized(
                [150., 20.],
                Label::new(path.file_name().unwrap_or_default().to_string_lossy()).truncate(),
            )
            .on_hover_text(path.display().to_string());
        } else if self.player.notice.starts_with("Install")
            || self.player.notice.starts_with("Playback failed")
        {
            ui.label(&self.player.notice);
        }
    }
    fn media_action(&mut self, cmd: &str) -> Result<()> {
        let p = &mut self.player;
        let rows: Vec<_> = self.songs.iter().filter(|s| s.selected).collect();
        match cmd {
            "Play focused" | "External player" => {
                let path = self.browser.focus.clone().context("Focus a track")?;
                if cmd == "External player" {
                    std::thread::spawn(move || {
                        let _ = Command::new("xdg-open").arg(path).status();
                    });
                } else {
                    p.queue = vec![path];
                    p.play(0);
                }
            }
            "Queue checked" | "Play checked" => {
                ensure!(!rows.is_empty(), "Check tracks first");
                p.stop();
                p.queue = rows.iter().map(|s| s.path.clone()).collect();
                p.index = 0;
                if cmd == "Play checked" {
                    p.play(0)
                }
            }
            "Load / remap" => {
                let path = self.root.join(&p.input);
                let data = fs::read_to_string(&path)?;
                let new = playlist(&data, path.parent().unwrap(), &self.songs, &self.undo)?;
                p.stop();
                p.queue = new;
                p.index = 0;
                p.notice = "Review resolved paths below before exporting a new playlist".into();
            }
            "Save queue" => {
                let path = self.root.join(&p.output);
                ensure!(
                    matches!(
                        path.extension().and_then(|s| s.to_str()),
                        Some("m3u" | "m3u8")
                    ),
                    "Use .m3u or .m3u8"
                );
                archive::export(&path, encode(&p.queue)?.as_bytes())?;
                p.notice = "Saved".into()
            }
            "Inspect" => {
                let mut lines: Vec<_> = rows.iter().map(|s| info(&s.path)).collect();
                for e in self.root.read_dir()? {
                    let e = e?;
                    let path = e.path();
                    if e.file_type()?.is_file()
                        && matches!(
                            path.extension()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_lowercase()
                                .as_str(),
                            "wma" | "asf" | "dsf" | "m4p" | "tta" | "ofs" | "ofr" | "wmv"
                        )
                    {
                        lines.push(format!(
                            "Excluded • unsupported or potentially protected • {}",
                            path.display()
                        ));
                    }
                }
                p.info = lines.join("\n");
            }
            _ => {
                ensure!(
                    p.loss && self.cover.is_none(),
                    "Confirm possible frame loss and reset artwork first"
                );
                let mut jobs = Vec::new();
                for s in rows {
                    ensure!(mp3(&s.path), "Select MP3 files only");
                    let mut tags = s.tags.clone();
                    let existing = id3::Tag::read_from_path(&s.path).ok().map(|t| t.version());
                    let target = match cmd {
                        "Convert to v2.3" => id3::Version::Id3v23,
                        "Convert to v2.4" => id3::Version::Id3v24,
                        _ => {
                            let v = id3::v1::Tag::read_from_path(&s.path)?;
                            let genre = v.genre().unwrap_or_default().to_owned();
                            for (i, text) in [
                                (0, v.artist),
                                (1, v.title),
                                (2, v.album),
                                (3, v.year),
                                (4, genre),
                                (5, v.track.map(|x| x.to_string()).unwrap_or_default()),
                                (9, v.comment),
                            ] {
                                if tags[i].is_empty() {
                                    tags[i] = text;
                                }
                            }
                            existing
                                .filter(|x| *x != id3::Version::Id3v22)
                                .unwrap_or(id3::Version::Id3v24)
                        }
                    };
                    if tags != s.tags || existing != Some(target) {
                        jobs.push(Job {
                            song: s.clone(),
                            tags,
                            dest: s.path.clone(),
                            target: Some(target),
                        });
                    }
                }
                validate(&self.root, &jobs)?;
                self.jobs = jobs;
                p.open = false;
                p.loss = false;
            }
        }
        Ok(())
    }
    pub fn media_dialog(&mut self, ctx: &eg::Context) {
        if !self.player.open {
            return;
        }
        dialog(
            ctx,
            "media",
            "Playback, playlists and formats".into(),
            |ui| {
                ui.set_width(770.);
                let mut cmd = "";
                let p = &mut self.player;
                ui.horizontal(|ui| {
                    for x in [
                        "Play focused",
                        "Play checked",
                        "Queue checked",
                        "External player",
                    ] {
                        if ui.button(x).clicked() {
                            cmd = x;
                        }
                    }
                    p.controls(ui);
                });
                ui.horizontal(|ui| {
                    ui.label("M3U / M3U8");
                    ui.text_edit_singleline(&mut p.input);
                    if ui.button("Load / remap").clicked() {
                        cmd = "Load / remap";
                    }
                    ui.label("Uses the last rename for missing files");
                });
                ui.horizontal(|ui| {
                    ui.label("New playlist");
                    ui.text_edit_singleline(&mut p.output);
                    if ui.button("Save queue").clicked() {
                        cmd = "Save queue";
                    }
                    ui.label(format!("{} tracks", p.queue.len()));
                });
                ScrollArea::vertical()
                    .id_salt("queue")
                    .max_height(130.)
                    .show(ui, |ui| {
                        let mut play = None;
                        for (i, path) in p.queue.iter().enumerate() {
                            if ui
                                .selectable_label(
                                    p.index == i,
                                    format!("{}. {}", i + 1, path.display()),
                                )
                                .clicked()
                            {
                                play = Some(i)
                            }
                        }
                        if let Some(i) = play {
                            p.play(i)
                        }
                    });
                ui.separator();
                ui.strong("Inspect checked files and excluded media in this folder");
                ui.horizontal(|ui| {
                    for x in [
                        "Inspect",
                        "Convert to v2.3",
                        "Convert to v2.4",
                        "Fill missing from ID3v1",
                    ] {
                        if ui.button(x).clicked() {
                            cmd = x;
                        }
                    }
                });
                ui.checkbox(
                    &mut p.loss,
                    "Allow conversion after preview • incompatible and private frames may be lost",
                );
                ScrollArea::vertical()
                    .id_salt("inspect")
                    .max_height(110.)
                    .show(ui, |ui| {
                        for line in p.info.lines() {
                            ui.label(line);
                        }
                    });
                if ui.button("Close").clicked() {
                    p.open = false;
                    p.loss = false;
                }
                ui.label(&p.notice);
                if !cmd.is_empty() {
                    p.notice.clear();
                    if let Err(e) = self.media_action(cmd) {
                        self.player.notice = format!("{e:#}");
                    }
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn generate(path: &Path, args: &[&str]) -> Result<()> {
        ensure!(
            Command::new("ffmpeg")
                .args(["-v", "error", "-f", "lavfi", "-i", "sine=duration=0.22"])
                .args(args)
                .arg(path)
                .status()?
                .success(),
            "fixture"
        );
        Ok(())
    }
    #[test]
    fn legacy_conversion() -> Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path().join("Café.mp3");
        generate(
            &p,
            &[
                "-q:a",
                "3",
                "-metadata",
                "artist=Björk",
                "-metadata",
                "date=1987",
            ],
        )?;
        for v in [id3::Version::Id3v23, id3::Version::Id3v24] {
            let song = read(&p)?;
            let mut tags = song.tags.clone();
            tags[17] = "130".into();
            apply(
                d.path(),
                &Job {
                    song,
                    tags,
                    dest: p.clone(),
                    target: Some(v),
                },
                None,
            )?;
            assert_eq!(read(&p)?.tags[3], "1987");
            assert_eq!(read(&p)?.tags[0], "Björk");
        }
        Ok(())
    }
    #[test]
    fn alac_and_mp4() -> Result<()> {
        let d = tempfile::tempdir()?;
        for (name, codec) in [("test.m4a", "alac"), ("test.mp4", "aac")] {
            let p = d.path().join(name);
            generate(&p, &["-c:a", codec])?;
            let mut png = std::io::Cursor::new(Vec::new());
            image::RgbImage::new(32, 32).write_to(&mut png, image::ImageFormat::Png)?;
            for (title, cover) in [("Été", Some(png.get_ref().as_slice())), ("Été 2", None)] {
                let song = read(&p)?;
                let mut tags = song.tags.clone();
                tags[1] = title.into();
                apply(
                    d.path(),
                    &Job {
                        song,
                        tags,
                        dest: p.clone(),
                        target: None,
                    },
                    cover,
                )?;
                assert_eq!(artwork(&p)?, *png.get_ref());
            }
        }
        Ok(())
    }
    #[test]
    fn renamed_playlist() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = d.path();
        let src = root.join("old.flac");
        let dest = root.join("new.flac");
        let second = root.join("2.flac");
        generate(&src, &[])?;
        generate(&second, &[])?;
        let song = read(&src)?;
        let u = apply(
            root,
            &Job {
                tags: song.tags.clone(),
                song,
                dest: dest.clone(),
                target: None,
            },
            None,
        )?;
        let tracks = vec![read(&dest)?, read(&second)?];
        let q = playlist(
            "\u{feff}#EXTM3U\r\n2.flac\r\nold.flac\n2.flac",
            root,
            &tracks,
            &[u],
        )?;
        assert_eq!(q, [second.clone(), dest, second]);
        assert_eq!(playlist(&encode(&q)?, root, &tracks, &[])?, q);
        assert!(playlist("https://invalid/", root, &tracks, &[]).is_err());
        if std::env::var_os("TEST_FFPLAY").is_some() {
            let mut player = Player::default();
            player.queue = q;
            player.play(0);
            let ctx = eg::Context::default();
            for _ in 0..100 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                player.poll(&ctx);
                if player.child.is_none() {
                    break;
                }
            }
            assert_eq!(player.index, 2);
            assert_eq!(player.notice, "Queue is empty or finished");
        }
        Ok(())
    }
}
#[test]
fn legacy_and_multiple_values() -> Result<()> {
    use id3::TagLike;
    use std::io::Write;
    let d = tempfile::tempdir()?;
    let path = d.path().join("legacy.mp3");
    ensure!(
        Command::new("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "sine=duration=0.1"])
            .arg(&path)
            .status()?
            .success(),
        "generate"
    );
    let mut t = id3::Tag::new();
    t.set_title("Café");
    t.write_to_path(&path, id3::Version::Id3v22)?;
    let mut trailer = [0u8; 128];
    trailer[..3].copy_from_slice(b"TAG");
    fs::OpenOptions::new()
        .append(true)
        .open(&path)?
        .write_all(&trailer)?;
    let name = info(&path);
    assert!(name.contains("Id3v22") && name.contains("ID3v1"), "{name}");
    t.set_text_values("TPE1", ["A", "B"]);
    t.write_to_path(&path, id3::Version::Id3v24)?;
    let song = read(&path)?;
    let mut tags = song.tags.clone();
    tags[2] = "Album".into();
    apply(
        d.path(),
        &Job {
            song,
            tags,
            dest: path.clone(),
            target: None,
        },
        None,
    )?;
    let saved = id3::Tag::read_from_path(&path)?;
    assert_eq!(
        saved
            .get("TPE1")
            .unwrap()
            .content()
            .text_values()
            .unwrap()
            .collect::<Vec<_>>(),
        ["A", "B"]
    );
    Ok(())
}

#[test]
fn pause_resume_and_stop() -> Result<()> {
    let mut player = Player::default();
    player.child = Some(Command::new("sleep").arg("10").spawn()?);
    player.pause()?;
    assert!(player.paused);
    player.pause()?;
    assert!(!player.paused);
    player.stop();
    assert!(player.child.is_none());
    Ok(())
}
