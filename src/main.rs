mod albums;
mod archive;
mod browser;
mod classic;
mod convert;
mod discogs;
mod editor;
mod gain;
mod lyrics;
mod matching;
mod media;
mod protection;
mod recognition;
mod updater;
mod web;
use browser::*;
mod library;
mod online;
#[cfg(test)]
mod tests;
use anyhow::{ensure, Context, Result};
use eframe::egui::{self as eg, *};
use library::*;
use online::*;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{channel, Receiver},
};

const TEAL: Color32 = Color32::from_rgb(92, 220, 189);
const BLUE: Color32 = Color32::from_rgb(33, 53, 72);

#[derive(Default)]
struct App {
    recognition: recognition::Panel,
    protection: protection::Panel,
    updater: updater::Updater,
    converter: convert::Converter,
    gain: gain::Panel,
    albums: albums::Panel,
    guide: bool,
    write_failure: Option<String>,
    player: media::Player,
    archive: archive::Archive,
    root: PathBuf,
    address: String,
    recursive: bool,
    browser: Browser,
    songs: Vec<Song>,
    filter: String,
    status: String,
    tab: usize,
    pattern: String,
    edits: Fields,
    number: bool,
    start: usize,
    trim: bool,
    swap: bool,
    underscores: bool,
    case: usize,
    import_case: usize,
    import_spaces: bool,
    enabled: Slots<bool>,
    mixed: Slots<bool>,
    copied: bool,
    loaded_rows: Vec<usize>,
    loaded_checks: Slots<bool>,
    profile_name: String,
    step: usize,
    padding: usize,
    restart: usize,
    mask_dialog: bool,
    mask_draft: String,
    extra: bool,
    editor: editor::Editor,
    web: Option<web::Web>,
    compare_art: bool,
    album: Option<Album>,
    tracks: Vec<Track>,
    mapping: matching::Mapping,
    offset: usize,

    texture: Option<TextureHandle>,
    cover: Option<Vec<u8>>,
    image_path: String,
    jobs: Vec<Job>,
    writing: Option<Batch>,
    undo: Vec<Undo>,
    undo_dialog: bool,
}
fn visible(song: &Song, q: &str) -> bool {
    q.is_empty()
        || song.path.to_string_lossy().to_lowercase().contains(q)
        || song.tags[..10].iter().any(|v| v.to_lowercase().contains(q))
}
fn decode_cover(bytes: &[u8]) -> Result<image::DynamicImage> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let mut limit = image::Limits::default();
    limit.max_image_width = Some(8192);
    limit.max_image_height = Some(8192);
    limit.max_alloc = Some(128 * 1024 * 1024);
    r.limits(limit);
    Ok(r.decode()?)
}
fn texture(ctx: &eg::Context, bytes: &[u8]) -> Result<TextureHandle> {
    let decoded = decode_cover(bytes)?;
    let label = format!(
        "{} x {}   {:.1} KB",
        decoded.width(),
        decoded.height(),
        bytes.len() as f64 / 1024.
    );
    let img = decoded.thumbnail(650, 650).to_rgba8();
    Ok(ctx.load_texture(
        label,
        ColorImage::from_rgba_unmultiplied([img.width() as _, img.height() as _], &img),
        Default::default(),
    ))
}
#[derive(Default, PartialEq, Clone, Copy)]
enum Scope {
    #[default]
    Checked,
    Focused,
    Folder,
}
impl Scope {
    fn for_app(a: &App) -> Self {
        if a.songs.iter().any(|s| s.selected) {
            Self::Checked
        } else if a.browser.focus.is_some() {
            Self::Focused
        } else {
            Self::Folder
        }
    }
    fn includes(self, s: &Song, focus: Option<&PathBuf>) -> bool {
        match self {
            Self::Checked => s.selected,
            Self::Focused => Some(&s.path) == focus,
            Self::Folder => true,
        }
    }
    fn ui(&mut self, ui: &mut Ui, songs: &[Song], focus: Option<&PathBuf>) {
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(self, Self::Checked, "Checked files");
            ui.radio_value(self, Self::Focused, "Focused file");
            ui.radio_value(self, Self::Folder, "Open folder");
            ui.label(format!(
                "{} tracks",
                songs.iter().filter(|s| self.includes(s, focus)).count()
            ));
        });
        if *self == Self::Folder {
            ui.label("All loaded tracks, including filtered tracks and any loaded subfolders");
        }
    }
}
impl App {
    fn reset(&mut self) {
        self.browser.single = None;
        self.edits = Default::default();
        self.mixed = Default::default();
        self.copied = false;
        self.loaded_rows.clear();
        self.loaded_checks = Default::default();
        self.enabled = Default::default();
        self.trim = false;
        self.swap = false;
        self.number = false;
        self.cover = None;
        self.texture = None;
        self.album = None;
        self.tracks.clear();
        self.mapping = Default::default();

        self.offset = 0;
    }
    fn handle(&mut self, r: Result<()>) {
        if let Err(e) = r {
            self.status = format!("{e:#}")
        }
    }
    fn refresh_written(&mut self) {
        self.reset();
        self.songs.clear();
        self.navigate(&self.root.clone());
        self.browser.after_write = true;
    }
    fn plan(&self) -> Result<Vec<Job>> {
        let mut jobs = vec![];
        let mut mapped = std::collections::HashSet::new();
        if self.tab == 1 && self.browser.single.is_some() {
            let selected: Vec<_> = self.songs.iter().filter(|s| s.selected).collect();
            ensure!(
                selected.len() == 1 && Some(&selected[0].path) == self.browser.single.as_ref(),
                "Single-track values loaded. Reset edits before editing a different selection."
            );
        }
        let mut counters = std::collections::HashMap::new();
        for (n, s) in self.songs.iter().filter(|s| s.selected).enumerate() {
            let mut tags = s.tags.clone();
            let mut dest = s.path.clone();
            match self.tab {
                0 => {
                    let rel = mask(s, &self.pattern, &mut tags, false, n + 1)
                        .with_context(|| s.path.display().to_string())?;
                    let base = if rel.components().count() > 1 {
                        &self.root
                    } else {
                        s.path.parent().unwrap()
                    };
                    let stem = self.format_name(&rel);
                    dest = base.join(&rel).with_file_name(format!(
                        "{stem}.{}",
                        s.path.extension().unwrap().to_string_lossy()
                    ));
                }
                1 => {
                    if self.swap {
                        tags.swap(0, 1)
                    }
                    for (i, v) in self.edits.iter().enumerate() {
                        if self.enabled[i] && v.is_empty() {
                            tags[i].clear()
                        } else if self.enabled[i] {
                            tags[i] = v.clone()
                        }
                        if self.trim && i < 13 && i != 10 {
                            tags[i] = tags[i].trim().into()
                        }
                    }
                    if self.number {
                        let group = match self.restart {
                            1 => s.path.parent().map(PathBuf::from).unwrap_or_default(),
                            2 => PathBuf::from(&tags[6]),
                            _ => PathBuf::new(),
                        };
                        let next = counters.entry(group).or_insert(self.start);
                        tags[5] = format!("{:0width$}", *next, width = self.padding.max(1));
                        *next += self.step.max(1);
                    }
                }
                2 => {
                    tags = self
                        .parse_name(s)
                        .with_context(|| s.path.display().to_string())?;
                }
                _ => {
                    if !self.tracks.is_empty() {
                        let a = self.album.as_ref().context("Select an album")?;
                        let index = self
                            .mapping
                            .index(s, n, &self.tracks, self.offset)
                            .with_context(|| s.path.display().to_string())?;
                        ensure!(
                            mapped.insert(index),
                            "Two files match the same track. Review the mapping."
                        );
                        let t = self
                            .tracks
                            .get(index)
                            .context("Too many selected files for the available tracks")?;
                        for (i, v) in [
                            (0, &t.artist),
                            (1, &t.title),
                            (2, &a.name),
                            (3, &a.year),
                            (4, &a.genre),
                            (5, &t.number),
                            (6, &t.disc),
                            (7, &a.artist),
                        ] {
                            if self.mapping.fields[i]
                                && (!self.mapping.fill_only || tags[i].is_empty())
                                && !v.is_empty()
                            {
                                tags[i] = v.clone()
                            }
                        }
                    }
                }
            }
            if tags != s.tags || dest != s.path || self.cover.is_some() {
                jobs.push(Job {
                    target: None,
                    song: s.clone(),
                    dest,
                    tags,
                })
            }
        }
        validate(&self.root, &jobs)?;
        Ok(jobs)
    }
    fn save(&mut self) -> Result<()> {
        let jobs = std::mem::take(&mut self.jobs);
        validate(&self.root, &jobs)?;
        preflight(&self.root, &jobs, self.cover.as_deref())?;
        let journal = archive::journal(&self.root, &jobs, self.cover.is_some())?;
        if matches!(self.tab, 0 | 2) {
            let history = &mut self.browser.prefs.history[self.tab / 2];
            history.retain(|m| m != &self.pattern);
            history.insert(0, self.pattern.clone());
            history.truncate(10);
        }
        let root = self.root.clone();
        let cover = self.cover.clone();
        let total = jobs.len();
        let (send, receive) = channel();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::Builder::new()
            .name("verified-writes".into())
            .spawn(move || {
                for j in jobs {
                    if flag.load(std::sync::atomic::Ordering::Acquire) {
                        break;
                    }
                    if send.send(WriteEvent::Start(j.song.path.clone())).is_err() {
                        return;
                    }
                    match apply(&root, &j, cover.as_deref()) {
                        Ok(undo) => {
                            if send.send(WriteEvent::Saved(undo)).is_err() {
                                return;
                            }
                        }
                        Err(e) => {
                            let mut msg = format!("{} • {e:#}", j.song.path.display());
                            let report = journal.with_extension("error.txt");
                            match archive::export(&report, msg.as_bytes()) {
                                Ok(()) => msg
                                    .push_str(&format!("\nDetails saved to {}", report.display())),
                                Err(err) => {
                                    msg.push_str(&format!("\nCould not save error report: {err}"))
                                }
                            }
                            let _ = send.send(WriteEvent::Failed(msg));
                            return;
                        }
                    }
                }
                let _ = send.send(WriteEvent::Done);
            })?;
        self.writing = Some(Batch {
            receive,
            stop,
            total,
            current: Default::default(),
            completed: 0,
        });
        Ok(())
    }
    fn poll_batch(&mut self) {
        let Some(batch) = self.writing.as_mut() else {
            return;
        };
        let status = loop {
            use std::sync::mpsc::TryRecvError;
            match batch.receive.try_recv() {
                Ok(WriteEvent::Start(p)) => batch.current = p,
                Ok(WriteEvent::Saved(u)) => {
                    if batch.completed == 0 {
                        self.undo.clear();
                    }
                    batch.completed += 1;
                    self.undo.push(u);
                }
                Ok(WriteEvent::Failed(message)) => {
                    if self.web.is_none() {
                        self.write_failure = Some(message.clone());
                    }
                    break format!(
                        "Stopped after {} verified files • {message}",
                        batch.completed
                    );
                }
                Ok(WriteEvent::Done) => {
                    break format!(
                        "{} and verified {} of {} files • Originals in .groovetag-backups",
                        if batch.completed == batch.total {
                            "Saved"
                        } else {
                            "Stopped"
                        },
                        batch.completed,
                        batch.total
                    )
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    break format!(
                        "Save interrupted after {} files. Check backups.",
                        batch.completed
                    )
                }
            }
        };
        self.writing = None;
        self.refresh_written();
        self.status = status;
    }
    fn batch_progress(&self, ctx: &eg::Context) {
        let Some(b) = &self.writing else {
            return;
        };
        ctx.request_repaint_after(std::time::Duration::from_millis(70));
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            b.stop.store(true, std::sync::atomic::Ordering::Release);
        }
        dialog(ctx, "progress", "Saving and verifying files".into(), |ui| {
            ui.set_width(490.);
            ui.label(format!("{} of {} verified", b.completed, b.total));
            ui.add(ProgressBar::new(b.completed as f32 / b.total as f32));
            ui.add(Label::new(b.current.display().to_string()).truncate());
            if b.stop.load(std::sync::atomic::Ordering::Acquire) {
                ui.label("Stopping after the current file…");
            } else if ui.button("Stop after current file").clicked() {
                b.stop.store(true, std::sync::atomic::Ordering::Release);
            }
        });
    }
    fn revert(&mut self) -> Result<()> {
        self.undo_dialog = false;
        while let Some(u) = self.undo.last() {
            u.restore()?;
            self.undo.pop();
        }
        self.refresh_written();
        self.status = "Restored original files".into();
        Ok(())
    }
    fn online(&mut self, ui: &mut Ui) {
        if let Some(a) = &self.album {
            ui.strong(format!("{}   —   {}   {}", a.artist, a.name, a.year));
        }
        ui.horizontal(|ui| {
            if ui.button("Search again…").clicked() {
                self.open_web();
            }
            if !self.tracks.is_empty() {
                if ui.button("Match tracks…").clicked() {
                    self.mapping.open = true;
                }
                ui.label("Skip");
                ui.add(
                    DragValue::new(&mut self.offset).range(0..=self.tracks.len().saturating_sub(1)),
                );
                if ui.button("Discard tags").clicked() {
                    self.tracks.clear();
                }
            }
            if ui.button("Clear online edits").clicked() {
                self.tracks.clear();
                self.album = None;
                self.cover = None;
                self.texture = None;
                self.tab = 1;
            }
        });
        ScrollArea::vertical()
            .id_salt("tracks")
            .max_height(85.)
            .show(ui, |ui| {
                for t in self.tracks.iter().skip(self.offset) {
                    ui.label(format!(
                        "{} · {}    {} — {}",
                        t.disc, t.number, t.title, t.artist
                    ));
                }
            });
    }
    fn panels(&mut self, ui: &mut Ui, ctx: &eg::Context) {
        if !self.browser.prefs.collapsed {
            ui.add_enabled_ui(!self.scanning(), |ui| {
                ui.horizontal_top(|ui| {
                    let w = ui.available_width()
                        - if self.browser.prefs.hide_folder {
                            0.
                        } else {
                            158.
                        }
                        - if self.browser.prefs.hide_file {
                            0.
                        } else {
                            181.
                        };
                    ui.allocate_ui_with_layout(
                        vec2(w.min(860.), 164.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            let w = w.min(860.);
                            ui.set_min_width(w);
                            ScrollArea::horizontal()
                                .id_salt("editpanel")
                                .max_height(190.)
                                .show(ui, |ui| {
                                    ui.set_width(w.max(752.));
                                    self.editor(ui);
                                });
                        },
                    );
                    if !self.browser.prefs.hide_folder {
                        let panel = ui.vertical(|ui| {
                            ui.set_width(140.);
                            ui.horizontal(|ui| {
                                ui.colored_label(accent(ui), "Folder cover art");
                                if ui.small_button("×").clicked() {
                                    self.browser.prefs.hide_folder = true
                                }
                            });
                            if let Some(t) = &self.browser.folder_tex {
                                if ui
                                    .add(
                                        Image::new((
                                            t.id(),
                                            t.size_vec2() * (100. / t.size_vec2().max_elem()),
                                        ))
                                        .sense(Sense::click()),
                                    )
                                    .on_hover_text("Compare covers")
                                    .clicked()
                                {
                                    self.compare_art = true;
                                }
                                ui.small(t.name());
                                ui.horizontal(|ui| {
                                    if ui
                                        .button("Embed")
                                        .on_hover_text("Queue for checked files")
                                        .clicked()
                                    {
                                        self.texture = self.browser.folder_tex.clone();
                                        self.cover = self.browser.folder_bytes.clone();
                                        self.browser.prefs.hide_file = false;
                                    }
                                    if ui
                                        .button("Save")
                                        .on_hover_text(
                                            "Create folder.jpg or folder.png without overwriting",
                                        )
                                        .clicked()
                                    {
                                        let r = (|| {
                                            let v = self
                                                .browser
                                                .folder_bytes
                                                .as_ref()
                                                .context("No cover")?;
                                            let name = match image::guess_format(v)? {
                                                image::ImageFormat::Png => "folder.png",
                                                image::ImageFormat::Jpeg => "folder.jpg",
                                                _ => anyhow::bail!("Use PNG or JPG"),
                                            };
                                            use std::io::Write;
                                            fs::File::create_new(self.root.join(name))?
                                                .write_all(v)?;
                                            self.status = format!("Created {name}");
                                            Ok(())
                                        })();
                                        self.handle(r);
                                    }
                                });
                            } else {
                                ui.add_sized(
                                    [136., 108.],
                                    Label::new("Drag and drop cover art here"),
                                );
                            }
                        });
                        self.browser.folder_drop = Some(panel.response.rect);
                    }
                    if !self.browser.prefs.hide_file {
                        ui.vertical(|ui| {
                            ui.set_width(165.);
                            ui.horizontal(|ui| {
                                ui.colored_label(
                                    accent(ui),
                                    match &self.cover {
                                        None => "File cover art",
                                        Some(v) if v.is_empty() => "Remove cover",
                                        _ => "Cover queued",
                                    },
                                );
                                if ui.small_button("×").clicked() {
                                    self.browser.prefs.hide_file = true
                                }
                            });
                            if let Some(tex) = &self.texture {
                                if ui
                                    .add(
                                        Image::new((
                                            tex.id(),
                                            tex.size_vec2() * (88. / tex.size_vec2().max_elem()),
                                        ))
                                        .sense(Sense::click()),
                                    )
                                    .on_hover_text("Compare covers")
                                    .clicked()
                                {
                                    self.compare_art = true;
                                }
                                ui.small(tex.name());
                            } else {
                                ui.add_sized([160., 50.], Label::new("Drop a JPG or PNG"));
                            }
                            ui.add(
                                TextEdit::singleline(&mut self.image_path)
                                    .hint_text("Local image path")
                                    .desired_width(158.),
                            );
                            ui.horizontal(|ui| {
                                if ui.button("Load").clicked() {
                                    let result = (|| {
                                        ensure!(
                                            fs::metadata(&self.image_path)?.len() <= 12000000,
                                            "Image too large"
                                        );
                                        let v = fs::read(&self.image_path)?;
                                        self.texture = Some(texture(ctx, &v)?);
                                        self.cover = Some(v);
                                        Ok(())
                                    })();
                                    self.handle(result);
                                }
                                if ui.button("Remove").clicked() {
                                    self.cover = Some(vec![]);
                                    self.texture = None
                                }
                                if ui.button("Reset").clicked() {
                                    self.cover = None;
                                    self.texture = None;
                                    if let Some(i) = self
                                        .songs
                                        .iter()
                                        .position(|s| Some(&s.path) == self.browser.focus.as_ref())
                                    {
                                        self.inspect(i, ctx)
                                    }
                                }
                            });
                        });
                    }
                });
            });
        }
    }
    fn tools(&mut self, ui: &mut Ui, ctx: &eg::Context) {
        self.menu(ui);
        ui.separator();
        ui.horizontal(|ui| {
            for (n, name) in [
                "Rename Files  (F4)",
                "Multi File Tag Editor  (Ctrl+F4)",
                "Get Tags from File Name  (Shift+F4)",
                "Online  (F9)",
            ]
            .iter()
            .enumerate()
            {
                if ui.add(Button::new(*name).selected(self.tab == n)).clicked() {
                    if n == 3 {
                        self.open_web();
                    } else {
                        self.tab = n;
                    }
                    self.browser.prefs.collapsed = false;
                }
            }
        });
        self.panels(ui, ctx);
        ui.separator();
        self.toolbar(ui);
        ui.horizontal(|ui| {
            ui.label("Address");
            let input = ui.add(
                TextEdit::singleline(&mut self.address)
                    .desired_width(520.)
                    .hint_text("Music folder path"),
            );
            if ui.button("Open").clicked()
                || input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                || ui.checkbox(&mut self.recursive, "Subfolders").changed()
            {
                self.navigate(Path::new(&self.address.clone()))
            }
        });
        ui.add_enabled_ui(!self.scanning(), |ui| self.filters(ui));
    }
}
impl eframe::App for App {
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.browser.prefs.undo = std::mem::take(&mut self.undo);
        if let Err(e) = self.browser.prefs.save() {
            eprintln!("Saving settings failed: {e}")
        }
    }
    fn update(&mut self, ctx: &eg::Context, _: &mut eframe::Frame) {
        self.poll_batch();
        self.updater.poll(ctx);
        self.player.poll(ctx);
        let busy = self.web.is_some() || self.compare_art;
        let modal = self.write_failure.is_some()
            || self.writing.is_some()
            || self.archive.open
            || self.guide
            || self.converter.open
            || self.gain.open
            || self.albums.open
            || self.protection.open
            || self.recognition.open
            || self.player.open
            || !self.jobs.is_empty()
            || self.undo_dialog
            || self.mapping.open
            || self.mask_dialog
            || self.extra;
        self.finish_scan(ctx);
        if self.tab == 1 && self.jobs.is_empty() {
            self.load_unchecked();
        }
        let mut dropped = None;
        self.browser.prefs.size =
            ctx.input(|i| i.viewport().inner_rect.map(|r| [r.width(), r.height()]));
        self.browser.prefs.pos = ctx.input(|i| i.viewport().outer_rect.map(|r| [r.min.x, r.min.y]));
        if !modal && !busy && !self.scanning() && ctx.input(|i| i.key_pressed(Key::F5)) {
            if ctx.input(|i| i.modifiers.ctrl) {
                self.tab = 1;
                self.browser.prefs.collapsed = false;
                self.extra = self.songs.iter().any(|s| s.selected);
            } else if let Some(i) = self
                .songs
                .iter()
                .position(|s| Some(&s.path) == self.browser.focus.as_ref())
            {
                self.edit_one(i, ctx)
            }
        }
        if !modal && !busy && !self.scanning() && ctx.input(|i| i.key_pressed(Key::F10)) {
            self.open_identify();
        }
        if !modal && !busy && ctx.input(|i| i.key_pressed(Key::F9)) {
            self.open_web();
        }
        if !modal && !busy {
            ctx.input(|i| {
                if i.key_pressed(Key::F8) {
                    self.browser.prefs.collapsed ^= true
                }
                if i.key_pressed(Key::F4) {
                    self.browser.prefs.collapsed = false;
                    self.tab = if i.modifiers.ctrl {
                        1
                    } else if i.modifiers.shift {
                        2
                    } else {
                        0
                    }
                }

                if let Some(p) = i.raw.dropped_files.first().and_then(|f| f.path.as_ref()) {
                    dropped = Some((p.clone(), i.pointer.hover_pos()));
                }
            });
        }
        if let Some((p, pos)) = dropped {
            if p.is_dir() {
                self.navigate(&p)
            } else if !self.scanning() {
                let r = (|| {
                    ensure!(
                        p.is_file() && fs::metadata(&p)?.len() <= 12000000,
                        "Choose a JPEG or PNG up to 12 MB"
                    );
                    let v = fs::read(&p)?;
                    let t = texture(ctx, &v)?;
                    if pos
                        .is_some_and(|pt| self.browser.folder_drop.is_some_and(|r| r.contains(pt)))
                    {
                        self.browser.folder_tex = Some(t);
                        self.browser.folder_bytes = Some(v);
                        self.status =
                            "Folder preview only • Use Save to create a cover file".into();
                    } else {
                        self.texture = Some(t);
                        self.cover = Some(v);
                        self.browser.prefs.hide_file = false;
                        self.browser.prefs.collapsed = false;
                        self.status = "Cover queued for checked files".into();
                    }
                    Ok(())
                })();
                self.handle(r);
            }
        }
        self.browser.folder_drop = None;
        TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if self.updater.installed {
                    ui.strong(&self.updater.status);
                }
                self.status_bar(ui)
            });
        });
        TopBottomPanel::top("tools").show(ctx, |ui| {
            ui.add_enabled_ui(!modal && !busy, |ui| {
                self.tools(ui, ctx);
            });
        });
        let sidebar = SidePanel::left("folders")
            .default_width(self.browser.prefs.sidebar)
            .width_range(170.0..=460.0)
            .show(ctx, |ui| {
                ui.add_enabled_ui(!modal && !busy, |ui| {
                    ui.strong("Folders");
                    ui.menu_button("Artwork tools", |ui| {
                        if ui.button("Load folder.jpg").clicked() {
                            let result = (|| {
                                let p = self.root.join("folder.jpg");
                                ensure!(fs::metadata(&p)?.len() <= 12000000, "Image too large");
                                let v = fs::read(p)?;
                                self.texture = Some(texture(ctx, &v)?);
                                self.cover = Some(v);
                                self.status = "Cover ready for selected tracks".into();
                                Ok(())
                            })();
                            self.handle(result);
                            ui.close_menu();
                        }
                        if ui.button("Export cover to folder").clicked() {
                            let result = (|| {
                                use std::io::Write;
                                let bytes = match &self.cover {
                                    Some(bytes) => bytes.clone(),
                                    None => artwork(
                                        &self
                                            .songs
                                            .iter()
                                            .find(|s| Some(&s.path) == self.browser.focus.as_ref())
                                            .or_else(|| self.songs.iter().find(|s| s.selected))
                                            .context("Focus or check a track first")?
                                            .path,
                                    )?,
                                };
                                let name = match image::guess_format(&bytes)? {
                                    image::ImageFormat::Jpeg => "folder.jpg",
                                    image::ImageFormat::Png => "folder.png",
                                    _ => anyhow::bail!("Expected JPG or PNG"),
                                };
                                let path = self.root.join(name);
                                let mut file = fs::File::create_new(&path)
                                    .context("Cannot create cover. Check for an existing file")?;
                                file.write_all(&bytes)?;
                                self.status = format!("Saved {}", path.display());
                                Ok(())
                            })();
                            self.handle(result);
                            ui.close_menu();
                        }
                    });
                    self.tree(ui);
                });
            });
        self.browser.prefs.sidebar = sidebar.response.rect.width();
        CentralPanel::default()
            .frame(Frame::central_panel(&ctx.style()).fill(ctx.style().visuals.extreme_bg_color))
            .show(ctx, |ui| {
                ui.add_enabled_ui(!modal && !busy && !self.scanning(), |ui| self.table(ui));
            });
        self.dialogs(ctx);
        if self.web.is_none() {
            self.batch_progress(ctx);
        }
        if let Some(msg) = self.write_failure.clone() {
            dialog(ctx, "progress", "Write stopped".into(), |ui| {
                ui.set_width(490.);
                ui.label(&msg);
                if ui.button("Copy details").clicked() {
                    ui.ctx().copy_text(msg);
                }
                if ui.button("Close").clicked() {
                    self.write_failure = None;
                }
            });
        }
        self.mapping_dialog(ctx);
        self.web_window(ctx);
        self.compare_window(ctx);
        self.archive_dialog(ctx);
        self.media_dialog(ctx);
        self.conversion_dialog(ctx);
        self.gain_dialog(ctx);
        self.album_dialog(ctx);
        self.protection_dialog(ctx);
        self.identify_dialog(ctx);
        if self.guide {
            dialog(ctx, "guide", "GrooveTag user guide".into(), |ui| {
                ui.set_width(720.);
                if ui.button("Close").clicked() {
                    self.guide = false;
                }
                ScrollArea::vertical()
                    .max_height(ctx.screen_rect().height() * 0.65)
                    .show(ui, |ui| {
                        for line in include_str!("../GUIDE.md").lines() {
                            if let Some(title) = line.strip_prefix("## ") {
                                ui.heading(title);
                            } else {
                                ui.label(line);
                            }
                        }
                    });
            });
        }
        if !self.jobs.is_empty() {
            dialog(
                ctx,
                "review",
                format!("Review {} files", self.jobs.len()),
                |ui| {
                    ui.set_width((ctx.screen_rect().width() * 0.76).min(950.));

                    let visible = self.rows();
                    let hidden = self.songs.iter().filter(|s| s.selected).count()
                        - visible.iter().filter(|&&i| self.songs[i].selected).count();
                    if hidden > 0 {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            format!("Warning • {hidden} checked tracks are hidden by filters."),
                        );
                    }
                    if let Some(v) = &self.cover {
                        ui.colored_label(
                            accent(ui),
                            if v.is_empty() {
                                "Remove front cover"
                            } else {
                                "Embed new front cover"
                            },
                        );
                    }
                    ui.label("Each file is backed up and verified before continuing. Tag edits require FFmpeg and FFprobe.");
                    ScrollArea::vertical()
                        .max_height(ctx.screen_rect().height() * 0.56)
                        .show(ui, |ui| {
                            for job in &self.jobs {
                                ui.separator();
                                ui.strong(job.song.path.display().to_string());
if let Some(v)=job.target{ui.label(format!("Convert to {v:?} • Private or incompatible frames may be lost"));}
                                if job.dest != job.song.path {
                                    ui.colored_label(
                                        accent(ui),
                                        format!("-> {}", job.dest.display()),
                                    );
                                }
                                for n in 0..LABEL.len() {
                                    if job.tags[n] != job.song.tags[n] {
                                        ui.label(format!(
                                            "{}    {}   ->   {}",
                                            LABEL[n], job.song.tags[n], job.tags[n]
                                        ));
                                    }
                                }
                            }
                        });
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            if self.albums.preview {
                                self.cover = None;
                                self.albums.preview = false;
                            }
                            self.jobs.clear()
                        }
                        if ui.button("Apply changes").clicked() {
                            let r = self.save();
                            if self.albums.preview {
                                self.cover = None;
                                self.albums.preview = false;
                            }
                            self.handle(r)
                        }
                    });
                },
            );
        }
        if self.undo_dialog {
            dialog(
                ctx,
                "restore",
                format!("Restore {} original files?", self.undo.len()),
                |ui| {
                    if let Some(first) = self.undo.first() {
                        ui.label(format!("First original   {}", first.origin().display()));
                    }
                    if ui.button("Cancel").clicked() {
                        self.undo_dialog = false
                    }
                    if ui.button("Restore").clicked() {
                        let r = self.revert();
                        self.handle(r)
                    }
                },
            );
        }
    }
}
fn main() -> eframe::Result {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|v| v == "--verify-archive")
    {
        std::process::exit(protection::cli().unwrap_or_else(|e| {
            eprintln!("Verification failed • {e:#}");
            2
        }));
    }
    if std::env::args_os().nth(1).is_some_and(|v| v == "--version") {
        println!("GrooveTag {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let mut prefs = Prefs::read();
    let mut viewport = ViewportBuilder::default()
        .with_inner_size(prefs.size.unwrap_or([1340., 790.]))
        .with_min_inner_size([1000., 610.]);
    if let Some(pos) = prefs.pos {
        viewport = viewport.with_position(pos)
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "GrooveTag",
        options,
        Box::new(|cc| {
            let mut style = (*cc.egui_ctx.style()).clone();
            style.visuals = Visuals::dark();
            style.visuals.panel_fill = Color32::from_rgb(22, 29, 39);
            style.visuals.selection.bg_fill = Color32::from_rgb(23, 98, 97);
            style.spacing.button_padding = vec2(7., 3.);
            style.spacing.item_spacing = vec2(5., 3.);
            style.spacing.interact_size.y = 20.;
            style.spacing.window_margin = Margin::same(4);
            style
                .text_styles
                .insert(TextStyle::Body, FontId::proportional(12.5));
            style
                .text_styles
                .insert(TextStyle::Button, FontId::proportional(12.5));
            cc.egui_ctx.set_style(style);
            let mut a = App {
                pattern: "%1 - %2".into(),
                step: 1,
                padding: 1,
                start: 1,

                ..Default::default()
            };
            let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
            if prefs.light {
                cc.egui_ctx.set_visuals(classic::light())
            }
            a.undo = std::mem::take(&mut prefs.undo);
            a.browser.prefs = prefs;
            a.updater.correct_filename();
            if a.browser.prefs.auto_update {
                a.updater.start();
            }
            let p = std::env::args_os()
                .nth(1)
                .map(PathBuf::from)
                .or_else(|| {
                    a.browser
                        .prefs
                        .last
                        .is_dir()
                        .then(|| a.browser.prefs.last.clone())
                })
                .unwrap_or_else(|| {
                    if home.join("Music").is_dir() {
                        home.join("Music")
                    } else {
                        home
                    }
                });
            a.navigate(&p);
            Ok(Box::new(a))
        }),
    )
}

// Preserve modal input blocking while letting each title bar move independently.
fn dialog(ctx: &eg::Context, name: &str, title: String, contents: impl FnOnce(&mut Ui)) {
    let id = Id::new(name);
    let key = id.with("position");
    let mut offset = ctx.data(|d| d.get_temp::<Vec2>(key)).unwrap_or_default();
    let area = eg::Modal::default_area(id)
        .anchor(Align2::CENTER_CENTER, offset)
        .constrain(true);
    let response = eg::Modal::new(id).area(area).show(ctx, |ui| {
        let (rect, handle) = ui.allocate_exact_size(
            vec2(
                match name {
                    "full_editor" => (ctx.screen_rect().width() - 65.).min(956.),
                    "progress" => 490.,
                    "mask_dialog" => 498.,
                    "match" => (ctx.screen_rect().width() - 70.).min(930.),
                    "identify" => (ctx.screen_rect().width() - 90.).min(1030.),
                    "protect" => (ctx.screen_rect().width() - 90.).min(1040.),
                    "albums" => (ctx.screen_rect().width() - 70.).min(1020.),
                    "convert" => 760.,
                    "guide" => 720.,
                    "media" => 770.,
                    "archive" => 730.,
                    "review" => (ctx.screen_rect().width() * 0.76).min(950.),
                    _ => 320.,
                },
                25.,
            ),
            Sense::drag(),
        );
        ui.painter()
            .rect_filled(rect, 2., Color32::from_rgb(39, 83, 130));
        ui.painter().text(
            rect.left_center() + vec2(8., 0.),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(15.),
            Color32::WHITE,
        );
        let drag = handle.on_hover_cursor(CursorIcon::Move);
        if drag.dragged() {
            offset += drag.drag_delta();
            ctx.request_repaint();
        }
        contents(ui);
    });
    let bound = ((ctx.screen_rect().size() - response.response.rect.size()) * 0.5).max(Vec2::ZERO);
    ctx.data_mut(|d| d.insert_temp(key, offset.clamp(-bound, bound)));
}

enum WriteEvent {
    Start(PathBuf),
    Saved(Undo),
    Failed(String),
    Done,
}
struct Batch {
    receive: Receiver<WriteEvent>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    total: usize,
    completed: usize,
    current: PathBuf,
}
