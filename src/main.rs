mod browser;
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
    query: String,
    apple: bool,
    albums: Vec<Album>,
    album: Option<Album>,
    tracks: Vec<Track>,
    offset: usize,
    pending: Option<Receiver<Result<Reply>>>,
    texture: Option<TextureHandle>,
    cover: Option<Vec<u8>>,
    image_path: String,
    jobs: Vec<Job>,
    undo: Vec<Undo>,
    undo_dialog: bool,
}
fn visible(song: &Song, q: &str) -> bool {
    q.is_empty()
        || song.path.to_string_lossy().to_lowercase().contains(q)
        || song.tags[..10].iter().any(|v| v.to_lowercase().contains(q))
}
fn texture(ctx: &eg::Context, bytes: &[u8]) -> Result<TextureHandle> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let mut limit = image::Limits::default();
    limit.max_image_width = Some(8192);
    limit.max_image_height = Some(8192);
    limit.max_alloc = Some(128 * 1024 * 1024);
    r.limits(limit);
    let img = r.decode()?.thumbnail(300, 300).to_rgba8();
    Ok(ctx.load_texture(
        "cover",
        ColorImage::from_rgba_unmultiplied([img.width() as _, img.height() as _], &img),
        Default::default(),
    ))
}
impl App {
    fn reset(&mut self) {
        self.browser.single = None;
        self.edits = Default::default();
        self.trim = false;
        self.swap = false;
        self.number = false;
        self.cover = None;
        self.texture = None;
        self.album = None;
        self.tracks.clear();
        self.pending = None;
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
    fn request(&mut self, ctx: &eg::Context, f: impl FnOnce() -> Result<Reply> + Send + 'static) {
        let (tx, rx) = channel();
        self.pending = Some(rx);
        self.status = "Contacting music service…".into();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
    }
    fn poll(&mut self, ctx: &eg::Context) -> Result<()> {
        if let Some(reply) = self.pending.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.pending = None;
            match reply? {
                Reply::Albums(v) => {
                    self.status = format!("{} matches • Choose the edition", v.len());
                    self.albums = v;
                }
                Reply::Tracks(v) => {
                    self.offset = 0;
                    self.status = format!(
                        "{} tracks • Matched in file list order. Review before applying.",
                        v.len()
                    );
                    self.tracks = v;
                }
                Reply::Art(v) => {
                    self.texture = Some(texture(ctx, &v)?);
                    self.cover = Some(v);
                    self.status = "Cover ready to embed in selected tracks".into();
                }
            }
        }
        Ok(())
    }
    fn plan(&self) -> Result<Vec<Job>> {
        let mut jobs = vec![];
        if self.tab == 1 && self.browser.single.is_some() {
            let selected: Vec<_> = self.songs.iter().filter(|s| s.selected).collect();
            ensure!(
                selected.len() == 1 && Some(&selected[0].path) == self.browser.single.as_ref(),
                "Single-track values loaded. Reset edits before editing a different selection."
            );
        }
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
                    let mut stem = rel.file_stem().unwrap().to_string_lossy().into_owned();
                    if self.underscores {
                        stem = stem.replace(' ', "_")
                    }
                    stem = match self.case {
                        1 => stem.to_lowercase(),
                        2 => stem.to_uppercase(),
                        _ => stem,
                    };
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
                        if v == "<clear>" {
                            tags[i].clear()
                        } else if !v.is_empty() {
                            tags[i] = v.clone()
                        }
                        if self.trim {
                            tags[i] = tags[i].trim().into()
                        }
                    }
                    if self.number {
                        tags[5] = (self.start + n).to_string()
                    }
                }
                2 => {
                    mask(s, &self.pattern, &mut tags, true, n + 1)
                        .with_context(|| s.path.display().to_string())?;
                }
                _ => {
                    if !self.tracks.is_empty() {
                        let a = self.album.as_ref().context("Select an album")?;
                        let t = self
                            .tracks
                            .get(n + self.offset)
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
                            if !v.is_empty() {
                                tags[i] = v.clone()
                            }
                        }
                    }
                }
            }
            if tags != s.tags || dest != s.path || self.cover.is_some() {
                jobs.push(Job {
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
        self.undo.clear();
        for j in &jobs {
            match apply(&self.root, j, self.cover.as_deref()) {
                Ok(u) => self.undo.push(u),
                Err(e) => {
                    let n = self.undo.len();
                    self.refresh_written();
                    return Err(e.context(format!(
                        "Stopped after {n} files • {}",
                        j.song.path.display()
                    )));
                }
            }
        }
        self.refresh_written();
        self.status = format!(
            "Saved {} files • Originals in .groovetag-backups",
            jobs.len()
        );
        Ok(())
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
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.apple, true, "iTunes");
            ui.selectable_value(&mut self.apple, false, "MusicBrainz");
            let input = ui.add(
                TextEdit::singleline(&mut self.query)
                    .hint_text("Artist and album")
                    .desired_width(270.),
            );
            if ui.button("Search").clicked()
                || (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                let q = self.query.trim().to_owned();
                let apple = self.apple;
                if !q.is_empty() {
                    self.reset();
                    self.albums.clear();
                    self.request(ui.ctx(), move || search(&q, apple));
                }
            }
            if ui.button("Use selected tags").clicked() {
                if let Some(s) = self.songs.iter().find(|s| s.selected) {
                    self.query = format!("{} {}", s.tags[0], s.tags[2]);
                }
            }
        });
        ui.columns(2,|u|{
 ScrollArea::vertical().id_salt("albums").max_height(137.).show(&mut u[0],|ui|{
 for a in &self.albums{
 if ui.selectable_label(self.album.as_ref().is_some_and(|x|x.id==a.id),format!("{}  •  {}  ({})   {}",a.artist,a.name,a.year,a.info)).clicked(){
 self.album=Some(a.clone());self.tracks.clear();self.cover=None;self.texture=None;
 }
 }
 });
 let ui=&mut u[1];
 if let Some(a)=self.album.clone(){
 ui.horizontal_wrapped(|ui|{
 if ui.button("Get tags").clicked(){let b=a.clone();self.request(ui.ctx(),move||tracks(&b))}
 if ui.button("Get cover").clicked(){self.request(ui.ctx(),move||art(&a))}
 if !self.tracks.is_empty(){
 if ui.button("Discard tags").clicked(){self.tracks.clear()}
 ui.label("Skip");ui.add(DragValue::new(&mut self.offset).range(0..=self.tracks.len().saturating_sub(1)));
 }
 });
 ScrollArea::vertical().id_salt("tracks").max_height(100.).show(ui,|ui|{
 for t in self.tracks.iter().skip(self.offset){ui.label(format!("{} · {}    {} — {}",t.disc,t.number,t.title,t.artist));}
 });
 }else{ui.label("Search by artist and album, then select a release.\nDownload tags, artwork or both. Track order follows the file list.");}
 });
    }
    fn editor(&mut self, ui: &mut Ui) {
        match self.tab {
            0 | 2 => {
                ui.horizontal(|ui| {
                    ui.label(if self.tab == 0 {
                        "File name mask"
                    } else {
                        "Path mask"
                    });
                    ui.add(TextEdit::singleline(&mut self.pattern).desired_width(355.));
                    ComboBox::from_id_salt("patterns")
                        .selected_text("Presets")
                        .show_ui(ui, |ui| {
                            for p in [
                                "%1 - %2",
                                "%6 - %2",
                                "%1/%3/%6 - %2",
                                "%aa/%4 - %3/%#-%6 %2",
                                "%1/%3/%7",
                            ] {
                                ui.selectable_value(&mut self.pattern, p.into(), p);
                            }
                        });
                });
                ui.add_space(6.);
                ui.colored_label(accent(ui)," %1  Artist       %2  Title       %3  Album       %4  Year       %5  Genre       %6  Track       %#  Disc       %aa  Album artist");
                ui.label(" %7  Filename       %8  Sequence       %9  Comment       %0  Bitrate       %b  BPM       %t  Duration");
                ui.add_space(5.);
                if self.tab == 0 {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.underscores, "Spaces to underscores");
                        for (i, v) in ["Keep case", "lowercase", "UPPERCASE"].iter().enumerate() {
                            ui.selectable_value(&mut self.case, i, *v);
                        }
                    });
                    ui.label("Use / to organize into folders under the open directory. Extensions are kept.");
                    if let Some(s) = self.songs.iter().find(|s| s.selected) {
                        if let Ok(p) = mask(s, &self.pattern, &mut s.tags.clone(), false, 1) {
                            let mut stem = p.file_stem().unwrap().to_string_lossy().into_owned();
                            if self.underscores {
                                stem = stem.replace(' ', "_")
                            }
                            stem = match self.case {
                                1 => stem.to_lowercase(),
                                2 => stem.to_uppercase(),
                                _ => stem,
                            };
                            let result = p.with_file_name(format!(
                                "{stem}.{}",
                                s.path.extension().unwrap().to_string_lossy()
                            ));
                            ui.colored_label(
                                accent(ui),
                                format!("First result    {}", result.display()),
                            );
                        }
                    }
                } else {
                    ui.label("Match the end of each path without its extension. Use / for folders. Example   %1/%3/%6 - %2");
                }
            }
            1 => {
                Grid::new("edits").spacing([9., 5.]).show(ui, |ui| {
                    for i in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 10] {
                        ui.label(LABEL[i]);
                        let field = if i == 10 {
                            TextEdit::multiline(&mut self.edits[i]).desired_rows(1)
                        } else {
                            TextEdit::singleline(&mut self.edits[i])
                        };
                        ui.add_sized(
                            [
                                ((ui.ctx().screen_rect().width() - 515.) / 3.).clamp(120., 320.),
                                22.,
                            ],
                            field,
                        );
                        if [2, 5, 8, 10].contains(&i) {
                            ui.end_row()
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.number, "Auto track #");
                    ui.add(DragValue::new(&mut self.start).range(1..=9999));
                    ui.checkbox(&mut self.trim, "Trim");
                    ui.checkbox(&mut self.swap, "Swap artist / title");
                    if ui.button("Clear inputs").clicked() {
                        self.browser.single = None;
                        self.edits = Default::default();
                        self.number = false;
                        self.swap = false;
                        self.trim = false
                    }
                });
                ui.small("Blank keeps the current value. Type <clear> to remove it. Double-click a filename to edit that track.");
            }
            _ => self.online(ui),
        }
    }
}
impl App {
    fn panels(&mut self, ui: &mut Ui, ctx: &eg::Context) {
        if !self.browser.prefs.collapsed {
            ui.add_enabled_ui(!self.scanning(), |ui| {
                ui.horizontal_top(|ui| {
                    let w = ui.available_width()
                        - if self.browser.prefs.hide_folder {
                            0.
                        } else {
                            149.
                        }
                        - if self.browser.prefs.hide_file {
                            0.
                        } else {
                            198.
                        };
                    ui.allocate_ui_with_layout(vec2(w, 187.), Layout::top_down(Align::Min), |ui| {
                        ui.set_min_width(w);
                        ScrollArea::horizontal()
                            .id_salt("editpanel")
                            .max_height(196.)
                            .show(ui, |ui| {
                                ui.set_width(w.max(790.));
                                self.editor(ui);
                            });
                    });
                    if !self.browser.prefs.hide_folder {
                        let panel = ui.vertical(|ui| {
                            ui.set_width(140.);
                            ui.horizontal(|ui| {
                                ui.colored_label(accent(ui), "Folder art");
                                if ui.small_button("×").clicked() {
                                    self.browser.prefs.hide_folder = true
                                }
                            });
                            if let Some(t) = &self.browser.folder_tex {
                                ui.image((
                                    t.id(),
                                    t.size_vec2() * (100. / t.size_vec2().max_elem()),
                                ));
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
                                ui.add_sized([136., 108.], Label::new("Drop folder cover"));
                            }
                        });
                        self.browser.folder_drop = Some(panel.response.rect);
                    }
                    if !self.browser.prefs.hide_file {
                        ui.vertical(|ui| {
                            ui.set_width(180.);
                            ui.horizontal(|ui| {
                                ui.colored_label(
                                    accent(ui),
                                    match &self.cover {
                                        None => "File art",
                                        Some(v) if v.is_empty() => "Remove cover",
                                        _ => "Cover queued",
                                    },
                                );
                                if ui.small_button("×").clicked() {
                                    self.browser.prefs.hide_file = true
                                }
                            });
                            if let Some(tex) = &self.texture {
                                ui.image((
                                    tex.id(),
                                    tex.size_vec2() * (91. / tex.size_vec2().max_elem()),
                                ));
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
            ui.heading(RichText::new("♫  GrooveTag").color(accent(ui)).strong());
            ui.separator();
            for (n, name) in [
                "Rename files   F4",
                "Multi-file tag editor",
                "Tags from filename",
                "Online   F9",
            ]
            .iter()
            .enumerate()
            {
                if ui.selectable_label(self.tab == n, *name).clicked() {
                    self.tab = n;
                    self.browser.prefs.collapsed = false;
                }
            }
            if ui
                .add_enabled(
                    !self.scanning() && !self.undo.is_empty(),
                    Button::new("Undo"),
                )
                .clicked()
            {
                self.undo_dialog = true
            }
        });
        ui.separator();
        self.panels(ui, ctx);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Address");
            let input = ui.add(
                TextEdit::singleline(&mut self.address)
                    .desired_width((ui.available_width() - 525.).max(145.))
                    .hint_text("Music folder path"),
            );
            if ui.button("Open").clicked()
                || input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
            {
                self.navigate(Path::new(&self.address.clone()))
            }
            if ui.checkbox(&mut self.recursive, "Subfolders").changed()
                || ui.button("Refresh").clicked()
            {
                self.navigate(Path::new(&self.address.clone()))
            }
            ui.add_enabled_ui(!self.scanning(), |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Reset edits").clicked() {
                        self.reset()
                    }
                    if ui
                        .add(
                            Button::new(
                                RichText::new("Preview changes")
                                    .color(Color32::BLACK)
                                    .strong(),
                            )
                            .fill(TEAL),
                        )
                        .clicked()
                    {
                        match self.plan() {
                            Ok(j) => self.jobs = j,
                            Err(e) => self.status = format!("{e:#}"),
                        }
                    }
                });
            });
        });
    }
}
impl eframe::App for App {
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if let Err(e) = self.browser.prefs.save() {
            eprintln!("Saving settings failed: {e}")
        }
    }
    fn update(&mut self, ctx: &eg::Context, _: &mut eframe::Frame) {
        let reply = self.poll(ctx);
        self.handle(reply);
        let busy = self.pending.is_some();
        let modal = !self.jobs.is_empty() || self.undo_dialog;
        self.finish_scan(ctx);
        let mut dropped = None;
        self.browser.prefs.size =
            ctx.input(|i| i.viewport().inner_rect.map(|r| [r.width(), r.height()]));
        self.browser.prefs.pos = ctx.input(|i| i.viewport().outer_rect.map(|r| [r.min.x, r.min.y]));
        if !modal && !busy && !self.scanning() && ctx.input(|i| i.key_pressed(Key::F5)) {
            if ctx.input(|i| i.modifiers.ctrl) {
                self.tab = 1;
                self.browser.prefs.collapsed = false;
            } else if let Some(i) = self
                .songs
                .iter()
                .position(|s| Some(&s.path) == self.browser.focus.as_ref())
            {
                self.edit_one(i, ctx)
            }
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
                if i.key_pressed(Key::F9) {
                    self.browser.prefs.collapsed = false;
                    self.tab = 3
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
            ui.horizontal_wrapped(|ui| self.status_bar(ui));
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
                    ui.heading("Folders");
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
                                            .find(|s| s.selected)
                                            .context("Select a track first")?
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
        CentralPanel::default().show(ctx, |ui| {
            ui.add_enabled_ui(!modal && !busy && !self.scanning(), |ui| self.table(ui));
        });
        if !self.jobs.is_empty() {
            eg::Modal::new(Id::new("review")).show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() * 0.76).min(950.));
                ui.heading(format!("Review {} files", self.jobs.len()));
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
                ui.label("Originals will be copied to .groovetag-backups in the open folder.");
                ScrollArea::vertical()
                    .max_height(ctx.screen_rect().height() * 0.56)
                    .show(ui, |ui| {
                        for job in &self.jobs {
                            ui.separator();
                            ui.strong(job.song.path.display().to_string());
                            if job.dest != job.song.path {
                                ui.colored_label(accent(ui), format!("-> {}", job.dest.display()));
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
                        self.jobs.clear()
                    }
                    if ui.button("Apply changes").clicked() {
                        let r = self.save();
                        self.handle(r)
                    }
                });
            });
        }
        if self.undo_dialog {
            eg::Modal::new(Id::new("restore")).show(ctx, |ui| {
                ui.heading(format!("Restore {} original files?", self.undo.len()));
                if ui.button("Cancel").clicked() {
                    self.undo_dialog = false
                }
                if ui.button("Restore").clicked() {
                    let r = self.revert();
                    self.handle(r)
                }
            });
        }
    }
}
fn main() -> eframe::Result {
    let prefs = Prefs::read();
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
            style.spacing.button_padding = vec2(9., 5.);
            style.spacing.item_spacing = vec2(7., 5.);
            cc.egui_ctx.set_style(style);
            let mut a = App {
                pattern: "%1 - %2".into(),
                start: 1,
                apple: true,
                ..Default::default()
            };
            let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
            if prefs.light {
                cc.egui_ctx.set_visuals(Visuals::light())
            }
            a.browser.prefs = prefs;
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
