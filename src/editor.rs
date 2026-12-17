use super::*;
use lofty::prelude::AudioFile;
use std::io::Write;

#[derive(Default)]
pub struct Editor {
    page: usize,
    path: Option<PathBuf>,
    info: String,
    frames: Vec<String>,
    error: String,
    confirm_discard: bool,
    confirm_timed: bool,
    lyrics_file: String,
    lookup: crate::lyrics::Lookup,
}

fn export(path: &str, data: &[u8]) -> Result<()> {
    fs::File::create_new(path)?.write_all(data)?;
    Ok(())
}

impl App {
    fn queue_art(&mut self, ctx: &eg::Context, p: &Path) -> Result<()> {
        ensure!(
            p.is_file() && p.metadata()?.len() <= 12_000_000,
            "Choose a JPEG or PNG up to 12 MB"
        );
        let bytes = fs::read(p)?;
        self.texture = Some(texture(ctx, &bytes)?);
        self.cover = Some(bytes);
        self.browser.prefs.hide_file = false;
        Ok(())
    }
    fn art_panel(&mut self, ui: &mut Ui) {
        ui.strong(match &self.cover {
            None => "File cover art",
            Some(v) if v.is_empty() => "Remove front cover",
            _ => "Embed in checked files",
        });
        if let Some(tex) = &self.texture {
            ui.image((
                tex.id(),
                tex.size_vec2() * (151. / tex.size_vec2().max_elem()),
            ));
            ui.small(tex.name());
        } else {
            ui.add_sized([177., 130.], Label::new("Drop cover art here\nJPEG or PNG"));
        }
        ui.add(
            TextEdit::singleline(&mut self.image_path)
                .desired_width(182.)
                .hint_text("Image path"),
        );
        ui.horizontal(|ui| {
            if ui.button("Add").clicked() {
                let r = self.queue_art(ui.ctx(), Path::new(&self.image_path.clone()));
                self.editor.error = r.err().map(|e| e.to_string()).unwrap_or_default();
            }
            if ui.button("Folder art").clicked() {
                if let Some(bytes) = &self.browser.folder_bytes {
                    self.cover = Some(bytes.clone());
                    self.texture = self.browser.folder_tex.clone();
                    self.browser.prefs.hide_file = false;
                } else {
                    self.editor.error = "No folder cover found".into()
                }
            }
            if ui.button("Remove").clicked() {
                self.cover = Some(vec![]);
                self.texture = None;
            }
        });
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.texture.is_some(), Button::new("Save to file"))
                .on_hover_text("Enter a new filename in the image path box")
                .clicked()
            {
                let r = (|| {
                    let bytes = match &self.cover {
                        Some(v) => v.clone(),
                        None => artwork(self.editor.path.as_ref().context("Select a file")?)?,
                    };
                    export(&self.image_path, &bytes)
                })();
                self.editor.error = r
                    .err()
                    .map(|e: anyhow::Error| e.to_string())
                    .unwrap_or_default();
            }
            if ui.button("Keep original").clicked() {
                self.cover = None;
                if let Some(i) = self
                    .songs
                    .iter()
                    .position(|s| Some(&s.path) == self.editor.path.as_ref())
                {
                    self.inspect(i, ui.ctx());
                }
            }
        });
    }
    fn lyrics_search(&mut self, ui: &mut Ui) {
        self.editor
            .lookup
            .show(ui, &mut self.edits[10], &mut self.enabled[10]);
    }
    fn lyrics_panel(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.enabled[10], "Write lyrics");
        ui.add_enabled(
            self.enabled[10],
            TextEdit::multiline(&mut self.edits[10])
                .hint_text(if self.mixed[10] { "Mixed values" } else { "" })
                .desired_rows(4)
                .desired_width(895.),
        );
        if self.songs.iter().filter(|s| s.selected).count() == 1 {
            self.lyrics_search(ui);
            if let Some(path) = self.browser.single.as_ref().filter(|p| mp3(p)) {
                if ui
                    .add_enabled(
                        !self.editor.lookup.timed().is_empty(),
                        Button::new("Embed / replace GrooveTag SYLT only…"),
                    )
                    .clicked()
                {
                    self.editor.confirm_timed = true;
                }
                if self.editor.confirm_timed {
                    ui.label("Save timed lyrics only to this MP3? Other edits stay staged.");
                    if ui.button("Write timed lyrics now").clicked() {
                        self.editor.confirm_timed = false;
                        let result = (|| -> Result<()> {
                            let song = self
                                .songs
                                .iter_mut()
                                .find(|s| s.selected && s.path == *path)
                                .context("Select this track")?;
                            let undo = save_timing(
                                &self.root,
                                song,
                                self.editor.lookup.timed(),
                                self.browser.prefs.preserve_time,
                            )?;
                            self.undo = vec![undo];
                            *song = read(path)?;
                            song.selected = true;
                            self.status =
                                "Verified synchronized lyrics • Original in .groovetag-backups"
                                    .into();
                            Ok(())
                        })();
                        self.editor.error = match result {
                            Ok(()) => {
                                if !self.editor.frames.iter().any(|f| f == "SYLT") {
                                    self.editor.frames.push("SYLT".into());
                                }
                                String::new()
                            }
                            Err(e) => format!("{e:#}"),
                        };
                    }
                    if ui.button("Keep existing timing").clicked() {
                        self.editor.confirm_timed = false;
                    }
                }
            }
        } else {
            ui.small("Use Tools → Batch timed lyrics to review matches for checked files.");
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Remove leading spaces").clicked() {
                self.edits[10] = self.edits[10]
                    .lines()
                    .map(str::trim_start)
                    .collect::<Vec<_>>()
                    .join("\n");
                self.enabled[10] = true;
            }
            ui.add(TextEdit::singleline(&mut self.editor.lyrics_file).hint_text("Text file path"));
            if ui.button("Load from text file").clicked() {
                match fs::read_to_string(&self.editor.lyrics_file) {
                    Ok(s) => {
                        self.edits[10] = s;
                        self.enabled[10] = true
                    }
                    Err(e) => self.editor.error = e.to_string(),
                }
            }
            if ui.button("Save to text file").clicked() {
                if let Err(e) = export(&self.editor.lyrics_file, self.edits[10].as_bytes()) {
                    self.editor.error = e.to_string()
                }
            }
            if ui.button("Sentence case").clicked() {
                self.edits[10] = self.edits[10]
                    .lines()
                    .map(|line| {
                        let mut c = line.chars();
                        c.next()
                            .map(|v| format!("{}{}", v.to_uppercase(), c.as_str().to_lowercase()))
                            .unwrap_or_default()
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                self.enabled[10] = true;
            }
            if ui.button("Clear").clicked() {
                self.edits[10].clear();
                self.enabled[10] = true
            }
        });
    }
    // Keep the displayed sort and filter order when saving one track at a time.
    pub fn save_track(&mut self, ctx: &eg::Context, next: Option<usize>) -> Result<()> {
        let path = self.browser.single.as_ref().context("Open one track")?;
        let current = self
            .songs
            .iter()
            .position(|s| &s.path == path)
            .context("Track no longer listed")?;
        ensure!(
            self.songs[current].selected && self.songs.iter().filter(|s| s.selected).count() == 1,
            "Select just this track"
        );
        let changed = self.cover.is_some()
            || self.swap
            || self.trim
            || self.number
            || self
                .edits
                .iter()
                .enumerate()
                .any(|(i, v)| self.enabled[i] && v != &self.songs[current].tags[i]);
        if changed {
            let jobs = self.plan()?;
            preflight(&self.root, &jobs, self.cover.as_deref())?;
            let journal = crate::archive::journal(&self.root, &jobs, self.cover.is_some())?;
            let pending = recovery::Pending::begin(&journal)?;
            let undo = apply_progress(
                &self.root,
                &jobs[0],
                self.cover.as_deref(),
                self.browser.prefs.preserve_time,
                Some(&pending),
                |_| {},
            )?;
            pending.finish()?;
            self.undo = vec![undo];
            let mut saved = read(path)?;
            saved.selected = true;
            self.songs[current] = saved;
            self.status = "Saved and verified 1 file • Original in .groovetag-backups".into();
        }
        self.editor = Editor::default();
        if let Some(target) = next {
            self.edit_one(target, ctx);
        } else {
            self.extra = false;
            self.reset();
            self.inspect(current, ctx);
        }
        Ok(())
    }
    pub fn tag_editor(&mut self, ctx: &eg::Context) {
        self.tab = 1;
        self.load_unchecked();
        let count = self.songs.iter().filter(|s| s.selected).count();
        let first = self
            .songs
            .iter()
            .position(|s| s.selected && Some(&s.path) == self.browser.focus.as_ref())
            .or_else(|| self.songs.iter().position(|s| s.selected));
        if let Some(i) = first {
            let p = self.songs[i].path.clone();
            if self.editor.path.as_ref() != Some(&p) {
                self.editor = Editor {
                    path: Some(p.clone()),
                    ..Default::default()
                };
                self.browser.focus = Some(p.clone());
                self.editor.lookup.init(&self.songs[i]);
                self.inspect(i, ctx);
                if let Ok(f) = lofty::read_from_path(&p) {
                    let a = f.properties();
                    let secs = a.duration().as_secs();
                    self.editor.info = format!(
                        "Duration   {}:{:02}     •     {} kbps\n{} Hz     •     {} channels",
                        secs / 60,
                        secs % 60,
                        self.songs[i].bitrate,
                        a.sample_rate().unwrap_or_default(),
                        a.channels().unwrap_or_default()
                    );
                }
                if mp3(&p) {
                    if let Ok(t) = id3::Tag::read_from_path(&p) {
                        self.editor.info += &format!("\n{}", t.version());
                        self.editor.frames = t.frames().map(|f| f.id().to_owned()).collect();
                    }
                }
            }
        }
        if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
            let r = self.queue_art(ctx, &p);
            self.editor.error = r.err().map(|e| e.to_string()).unwrap_or_default();
            self.editor.page = 0;
        }
        dialog(
            ctx,
            "full_editor",
            format!(
                "Tag Editor   [{count} {}]",
                if count == 1 { "file" } else { "files" }
            ),
            |ui| self.editor_contents(ui, count),
        );
        if !self.extra {
            self.editor = Editor::default();
        }
    }
    fn editor_page(&mut self, ui: &mut Ui, width: f32) {
        ui.set_min_size(vec2(width - 16., 315.));
        match self.editor.page {
            0 => {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        for i in [1, 0, 2, 3, 4, 9, 8, 13, 14, 15, 16] {
                            self.field(ui, i, 206.)
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        for i in [5, 6, 17, 18, 11, 19, 7] {
                            self.field(ui, i, 133.)
                        }
                        ui.small("Rating 0–255   •   Compilation 1 or 0");
                        ui.strong("File information");
                        ui.label(&self.editor.info);
                    });
                    ui.separator();
                    ui.vertical(|ui| self.art_panel(ui));
                });
            }
            1 => self.lyrics_panel(ui),
            6 => {
                ui.label("ID3v2.4 frame reference   •   A check indicates a frame present in the focused MP3.");
                ui.label("Specialized binary and timing frames are read-only. Text fields show their frame ID on hover.");
                ui.label(format!(
                    "Actual frame IDs   {}",
                    self.editor.frames.join(" ")
                ));
                for line in CATALOG.trim().lines() {
                    let (id, desc) = line.split_once(' ').unwrap();
                    let present = self.editor.frames.iter().any(|v| v == id);
                    ui.monospace(format!(
                        "{}  {id}    {desc}",
                        if present { "✓" } else { " " }
                    ));
                }
            }
            page => {
                let range = match page {
                    2 => 20..33,
                    3 => 33..46,
                    4 => 46..52,
                    7 => 77..LABEL.len(),
                    _ => 52..77,
                };
                if page == 2 {
                    ui.horizontal(|ui| {
                        self.field(ui, 7, 245.);
                        self.field(ui, 12, 245.);
                    });
                }
                if page == 7 {
                    ui.horizontal(|ui| {
                        self.field(ui, 8, 245.);
                        self.field(ui, 12, 245.);
                    });
                    ui.small("Work and movement fields use named metadata on MP3 and Vorbis comments on FLAC.");
                }
                if page == 5 {
                    ui.small(
                        "Use role=name for credits. Separate pairs with a semicolon and a space.",
                    );
                }
                for pair in range.collect::<Vec<_>>().chunks(2) {
                    ui.horizontal(|ui| {
                        for &i in pair {
                            self.field(ui, i, 245.)
                        }
                    });
                }
            }
        }
    }
    fn editor_contents(&mut self, ui: &mut Ui, count: usize) {
        let ctx = ui.ctx().clone();
        let hidden = count
            - self
                .rows()
                .iter()
                .filter(|&&i| self.songs[i].selected)
                .count();
        if hidden > 0 {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!(
                    "{hidden} checked files are hidden. Review the preview to apply this batch."
                ),
            );
        }
        let width = (ctx.screen_rect().width() - 65.).min(956.);
        ui.set_width(width);
        ui.horizontal(|ui| {
            if let Some(p) = &self.editor.path {
                ui.add(Label::new(p.display().to_string()).truncate());
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (i, name) in [
                "General",
                "Lyrics",
                "Additional",
                "More Additional",
                "Sorting",
                "ID3v2.4",
                "Frames",
                "Classical",
            ]
            .iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.editor.page, i, *name);
            }
        });
        ui.separator();
        ScrollArea::both()
            .id_salt(self.editor.page)
            .max_height((ctx.screen_rect().height() - 225.).min(334.))
            .show(ui, |ui| {
                self.editor_page(ui, width);
            });
        ui.separator();
        ui.label("Check a field to edit it. A checked blank clears it. Cover changes apply to every checked file.");
        if self.swap || self.number || self.trim {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Quick editor transformations are also active.",
            );
        }
        if !self.editor.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.editor.error);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Select populated").clicked() {
                for i in 0..LABEL.len() {
                    self.enabled[i] = !self.edits[i].is_empty() && !self.mixed[i]
                }
            }
            if ui.button("Select none").clicked() {
                self.enabled.fill(false)
            }
            if ui.button("Clear checked").clicked() {
                for i in 0..LABEL.len() {
                    if self.enabled[i] {
                        self.edits[i].clear()
                    }
                }
            }
            if self.browser.single.is_some() {
                if let Some(path) = self.browser.single.as_ref() {
                    self.player.preview(ui, path);
                }
                let visible = self.rows();
                let pos = visible
                    .iter()
                    .position(|&i| Some(&self.songs[i].path) == self.browser.single.as_ref());
                for (name, delta) in [("Save and Previous", -1), ("Save and Next", 1)] {
                    let target = pos
                        .and_then(|n| n.checked_add_signed(delta))
                        .and_then(|n| visible.get(n))
                        .copied();
                    if ui
                        .add_enabled(target.is_some(), Button::new(name))
                        .clicked()
                    {
                        if let Err(e) = self.save_track(&ctx, target) {
                            self.editor.error = format!("{e:#}")
                        }
                        return;
                    }
                }
            }
            if ui
                .button("Cancel")
                .on_hover_text("Discard staged edits")
                .clicked()
            {
                self.editor.confirm_discard = true;
            }
            if ui.button("Back").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.extra = false;
            }
            if ui.button("Preview changes").clicked() {
                match self.plan() {
                    Ok(j) => {
                        self.jobs = j;
                        self.extra = false
                    }
                    Err(e) => self.editor.error = format!("{e:#}"),
                }
            }
            if ui
                .add_enabled(
                    count > 0 && hidden == 0,
                    Button::new(format!("Apply  ({count})")).min_size(vec2(105., 24.)),
                )
                .on_hover_text("Save directly with backups")
                .clicked()
            {
                if self.browser.single.is_some() {
                    if let Err(e) = self.save_track(&ctx, None) {
                        self.editor.error = format!("{e:#}")
                    }
                    return;
                }
                match self.plan() {
                    Err(e) => self.editor.error = format!("{e:#}"),
                    Ok(j) => {
                        self.jobs = j;
                        self.extra = false;
                        let r = self.save();
                        self.handle(r);
                    }
                }
            }
        });
        if self.editor.confirm_discard {
            ui.horizontal(|ui| {
                ui.label("Discard all staged tag and cover edits?");
                if ui.button("Discard edits").clicked() {
                    self.extra = false;
                    self.reset();
                    if let Some(i) = self
                        .songs
                        .iter()
                        .position(|s| Some(&s.path) == self.browser.focus.as_ref())
                    {
                        self.inspect(i, &ctx);
                    }
                }
                if ui.button("Keep editing").clicked() {
                    self.editor.confirm_discard = false;
                }
            });
        }
    }
}
// ID3v2.4.0 native frames, section 4 index, https://id3.org/id3v2.4.0-frames
const CATALOG: &str = r#"
AENC Audio encryption
APIC Attached picture
ASPI Audio seek point index
COMM Comments
COMR Commercial frame
ENCR Encryption method registration
EQU2 Equalisation (2)
ETCO Event timing codes
GEOB General encapsulated object
GRID Group identification registration
LINK Linked information
MCDI Music CD identifier
MLLT MPEG location lookup table
OWNE Ownership frame
PRIV Private frame
PCNT Play counter
POPM Popularimeter
POSS Position synchronisation frame
RBUF Recommended buffer size
RVA2 Relative volume adjustment (2)
RVRB Reverb
SEEK Seek frame
SIGN Signature frame
SYLT Synchronised lyric/text
SYTC Synchronised tempo codes
TALB Album/Movie/Show title
TBPM BPM (beats per minute)
TCOM Composer
TCON Content type
TCOP Copyright message
TDEN Encoding time
TDLY Playlist delay
TDOR Original release time
TDRC Recording time
TDRL Release time
TDTG Tagging time
TENC Encoded by
TEXT Lyricist/Text writer
TFLT File type
TIPL Involved people list
TIT1 Content group description
TIT2 Title/songname/content description
TIT3 Subtitle/Description refinement
TKEY Initial key
TLAN Language(s)
TLEN Length
TMCL Musician credits list
TMED Media type
TMOO Mood
TOAL Original album/movie/show title
TOFN Original filename
TOLY Original lyricist(s)/text writer(s)
TOPE Original artist(s)/performer(s)
TOWN File owner/licensee
TPE1 Lead performer(s)/Soloist(s)
TPE2 Band/orchestra/accompaniment
TPE3 Conductor/performer refinement
TPE4 Interpreted, remixed, or otherwise modified by
TPOS Part of a set
TPRO Produced notice
TPUB Publisher
TRCK Track number/Position in set
TRSN Internet radio station name
TRSO Internet radio station owner
TSOA Album sort order
TSOP Performer sort order
TSOT Title sort order
TSRC ISRC (international standard recording code)
TSSE Software/Hardware and settings used for encoding
TSST Set subtitle
TXXX User defined text information frame
UFID Unique file identifier
USER Terms of use
USLT Unsynchronised lyric/text transcription
WCOM Commercial information
WCOP Copyright/Legal information
WOAF Official audio file webpage
WOAR Official artist/performer webpage
WOAS Official audio source webpage
WORS Official Internet radio station homepage
WPAY Payment
WPUB Publishers official webpage
WXXX User defined URL link frame
"#;
