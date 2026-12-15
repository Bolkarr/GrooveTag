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
                    .width(460.)
                    .truncate()
                    .selected_text(self.matches[self.index].label())
                    .show_ui(ui, |ui| {
                        for (i, m) in self.matches.iter().enumerate() {
                            ui.selectable_value(&mut self.index, i, m.label());
                        }
                    });
                let m = &self.matches[self.index];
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
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
    }
}
fn save_lrc(path: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("Missing folder")?)?;
    tmp.write_all(text.as_bytes())?;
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
