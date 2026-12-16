use super::*;
use serde::{Deserialize, Serialize};
use std::{
    cmp::Ordering as Order,
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
};

const HEAD: [&str; 16] = [
    "File name",
    "Artist",
    "Album",
    "Title",
    "Year",
    "Genre",
    "Track",
    "Time",
    "kbps",
    "Art",
    "Disc",
    "Album artist",
    "Composer",
    "Comment",
    "Size",
    "Type",
];
const WIDTH: [f32; 16] = [
    213., 145., 144., 166., 55., 90., 58., 56., 57., 43., 54., 145., 140., 165., 84., 60.,
];
const TAG: [usize; 16] = [0, 0, 2, 1, 3, 4, 5, 0, 0, 0, 6, 7, 8, 9, 0, 0];

#[derive(Deserialize, Serialize)]
#[serde(default)]
pub struct Prefs {
    pub auto_update: bool,
    pub undo: Vec<Undo>,
    pub exports: std::collections::BTreeMap<String, convert::Profile>,
    pub profiles: [std::collections::BTreeMap<String, String>; 2],
    pub history: [Vec<String>; 2],
    pub last: PathBuf,
    pub recent: Vec<PathBuf>,
    pub favorites: Vec<PathBuf>,
    pub light: bool,
    pub compact: bool,
    pub collapsed: bool,
    pub hide_folder: bool,
    pub hide_file: bool,
    pub hidden: bool,
    pub sidebar: f32,
    pub size: Option<[f32; 2]>,
    pub pos: Option<[f32; 2]>,
    columns: Vec<usize>,
    widths: [f32; 16],
    hidden_cols: [bool; 16],
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            undo: vec![],
            auto_update: true,
            exports: Default::default(),
            profiles: Default::default(),
            history: Default::default(),
            last: PathBuf::new(),
            recent: vec![],
            favorites: vec![],
            light: true,
            compact: true,
            collapsed: false,
            hide_folder: false,
            hide_file: false,
            hidden: false,
            sidebar: 246.,
            size: None,
            pos: None,
            columns: (0..16).collect(),
            widths: WIDTH,
            hidden_cols: [false; 16],
        }
    }
}
pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/".into())
}
impl Prefs {
    fn path() -> PathBuf {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home().join(".config"))
            .join("groovetag/browser.json")
    }
    pub fn read() -> Self {
        let mut p: Self = fs::read(Self::path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut keys = p.columns.clone();
        keys.sort();
        if keys != (0..16).collect::<Vec<_>>() {
            p.columns = (0..16).collect()
        }
        p.hidden_cols[0] = false;
        for w in &mut p.widths {
            *w = w.clamp(42., 100000.)
        }
        p
    }
    pub fn save(&self) -> Result<()> {
        use std::io::Write;
        let path = Self::path();
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(&serde_json::to_vec_pretty(self)?)?;
        file.as_file().sync_all()?;
        file.persist(&path)?;
        fs::File::open(dir)?.sync_all()?;
        Ok(())
    }
}
struct Worker {
    stop: Arc<AtomicBool>,
    found: Arc<AtomicUsize>,
    skipped: Arc<AtomicUsize>,
    result: Receiver<Result<(Vec<Song>, usize)>>,
    root: PathBuf,
    recursive: bool,
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
#[derive(Default)]
pub struct Browser {
    pub prefs: Prefs,
    worker: Option<Worker>,
    pub focus: Option<PathBuf>,
    pub single: Option<PathBuf>,
    pub after_write: bool,
    anchor: Option<PathBuf>,
    pub hide: bool,
    field: usize,
    pub folder_tex: Option<TextureHandle>,
    pub folder_bytes: Option<Vec<u8>>,
    pub folder_drop: Option<Rect>,
    expanded: HashSet<PathBuf>,
    children: HashMap<PathBuf, Vec<PathBuf>>,
    sort: Vec<(usize, bool)>,
    new_name: String,
    pub show_new: bool,
    pub skipped: usize,
    pub scan_recursive: bool,
}
fn duration(secs: u64) -> String {
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}
fn size(b: u64) -> String {
    if b < 1048576 {
        format!("{:.1} KB", b as f64 / 1024.)
    } else {
        format!("{:.1} MB", b as f64 / 1048576.)
    }
}
fn value(s: &Song, k: usize, root: &Path) -> String {
    match k {
        0 => s
            .path
            .strip_prefix(root)
            .unwrap_or(&s.path)
            .display()
            .to_string(),
        7 => duration(s.secs),
        8 => s.bitrate.to_string(),
        9 => if s.art { "Yes" } else { "–" }.into(),
        14 => size(s.bytes),
        15 => s
            .path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_uppercase(),
        _ => s.tags[TAG[k]].clone(),
    }
}
fn cell_text(s: &Song, k: usize, root: &Path) -> String {
    let text = value(s, k, root).replace(['\n', '\r'], " ");
    if k == 0 {
        format!("♫  {text}")
    } else {
        text
    }
}
fn compare(a: &Song, b: &Song, k: usize) -> Order {
    match k {
        0 => a.path.cmp(&b.path),
        6 | 10 => {
            let number = |s: &Song| {
                s.tags[TAG[k]]
                    .split('/')
                    .next()
                    .unwrap_or("")
                    .parse::<u32>()
                    .unwrap_or_default()
            };
            number(a).cmp(&number(b))
        }
        7 => a.secs.cmp(&b.secs),
        8 => a.bitrate.cmp(&b.bitrate),
        9 => a.art.cmp(&b.art),
        14 => a.bytes.cmp(&b.bytes),
        15 => a.path.extension().cmp(&b.path.extension()),
        _ => a.tags[TAG[k]]
            .to_lowercase()
            .cmp(&b.tags[TAG[k]].to_lowercase()),
    }
}
impl App {
    pub fn navigate(&mut self, p: &Path) {
        self.browser.worker = None;
        self.browser.after_write = false;
        if p.as_os_str().is_empty() {
            self.status = "Enter a folder path".into();
            return;
        }
        let root = match p.canonicalize() {
            Ok(r) if r.is_dir() => r,
            _ => {
                self.recursive = self.browser.scan_recursive;
                self.status = format!("Cannot open {}", p.display());
                self.address = self.root.display().to_string();
                return;
            }
        };
        let (tx, result) = channel();
        let worker = Worker {
            stop: Arc::default(),
            found: Arc::default(),
            skipped: Arc::default(),
            result,
            root: root.clone(),
            recursive: self.recursive,
        };
        let (stop, found, errors) = (
            worker.stop.clone(),
            worker.found.clone(),
            worker.skipped.clone(),
        );
        let recursive = self.recursive;
        std::thread::spawn(move || {
            let mut songs = vec![];
            let mut skipped = 0;
            let result = scan(&root, recursive, &mut songs, &mut skipped, &|n, e| {
                found.store(n, Ordering::Relaxed);
                errors.store(e, Ordering::Relaxed);
                !stop.load(Ordering::Relaxed)
            })
            .map(|_| {
                songs.sort_by(|a, b| a.path.cmp(&b.path));
                (songs, skipped)
            });
            let _ = tx.send(result);
        });
        self.address = worker.root.display().to_string();
        self.browser.worker = Some(worker);
    }
    pub fn scanning(&self) -> bool {
        self.browser.worker.is_some()
    }
    pub fn cancel_scan(&mut self) {
        self.browser.worker = None;
        self.address = self.root.display().to_string();
        self.recursive = self.browser.scan_recursive;
        self.status = "Scan cancelled".into()
    }
    pub fn finish_scan(&mut self, ctx: &eg::Context) {
        let Some(w) = self.browser.worker.as_ref() else {
            return;
        };
        let reply = match w.result.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
                return;
            }
            Err(_) => Err(anyhow::anyhow!("Scan worker stopped")),
        };
        let w = self.browser.worker.take().unwrap();
        match reply {
            Ok((songs, skipped)) => {
                let last = if self.browser.after_write {
                    Some(self.status.clone())
                } else {
                    None
                };
                let previous = self.browser.focus.clone();
                self.install(w.root.clone(), songs, skipped);
                if last.is_some() {
                    if let Some(i) = self
                        .songs
                        .iter()
                        .position(|s| Some(&s.path) == previous.as_ref())
                    {
                        self.browser.focus = previous;
                        self.inspect(i, ctx);
                    }
                }
                if let Some(msg) = last {
                    self.status = msg
                }
                self.browser.after_write = false;
                self.browser.scan_recursive = w.recursive;
                ctx.send_viewport_cmd(ViewportCommand::Title(format!(
                    "GrooveTag  •  {}",
                    self.root.display()
                )));
                self.folder_art(ctx);
            }
            Err(e) => {
                self.cancel_scan();
                self.status = format!("Scan failed • {e}")
            }
        }
    }
    pub fn install(&mut self, root: PathBuf, songs: Vec<Song>, skipped: usize) {
        self.reset();
        self.filter.clear();
        self.songs = songs;
        self.albums = Default::default();
        self.address = root.display().to_string();
        self.root = root.clone();
        let b = &mut self.browser;
        b.hide = false;
        b.focus = None;
        b.anchor = None;
        b.skipped = skipped;
        b.sort = vec![(0, false)];
        b.children.clear();
        b.expanded.insert(root.clone());
        if let Some(parent) = root.parent() {
            b.expanded.insert(parent.into());
        }
        b.prefs.last = root.clone();
        b.prefs.recent.retain(|p| p != &root);
        b.prefs.recent.insert(0, root);
        b.prefs.recent.truncate(12);
        self.status = if skipped == 0 {
            "Ready".into()
        } else {
            format!("{skipped} unreadable or linked files / folders skipped")
        };
    }
    pub fn folder_art(&mut self, ctx: &eg::Context) {
        self.browser.folder_bytes = None;
        self.browser.folder_tex = None;
        for name in [
            "folder.jpg",
            "folder.png",
            "cover.jpg",
            "cover.png",
            "front.jpg",
            "front.png",
            "folder.jpeg",
            "cover.jpeg",
            "front.jpeg",
            "Folder.jpg",
            "Cover.jpg",
            "Front.jpg",
            "Folder.png",
            "Cover.png",
            "Front.png",
        ] {
            let p = self.root.join(name);
            if p.symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= 12_000_000)
            {
                if let Ok(v) = fs::read(p) {
                    if let Ok(t) = texture(ctx, &v) {
                        self.browser.folder_tex = Some(t);
                        self.browser.folder_bytes = Some(v);
                        break;
                    }
                }
            }
        }
    }
    pub fn rows(&self) -> Vec<usize> {
        let q = self.filter.to_lowercase();
        let k = self.browser.field;
        self.songs
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                if self
                    .albums
                    .filter
                    .as_ref()
                    .is_some_and(|set| !set.contains(&s.path))
                {
                    return None;
                }
                if self.browser.hide && s.selected {
                    return None;
                }
                (q.is_empty()
                    || if k == 0 {
                        visible(s, &q)
                    } else {
                        value(s, k - 1, &self.root).to_lowercase().contains(&q)
                    })
                .then_some(i)
            })
            .collect()
    }
    pub fn check_list(&mut self, rows: &[usize], checked: bool) {
        for &i in rows {
            self.songs[i].selected = checked;
        }
        self.browser.anchor = None;
    }
    pub fn select_rows(&mut self, action: usize) {
        let rows = self.rows();
        match action {
            0 => {
                for s in &mut self.songs {
                    s.selected = false
                }
                for i in rows {
                    self.songs[i].selected = true
                }
            }
            1 => {
                for s in &mut self.songs {
                    s.selected = false
                }
            }
            2 => {
                for i in rows {
                    self.songs[i].selected = !self.songs[i].selected
                }
            }
            3 => self.browser.hide = true,
            _ => {
                self.browser.hide = false;
                self.albums.filter = None;
                self.filter.clear()
            }
        }
    }
    pub fn focus_row(&mut self, i: usize, rows: &[usize], ctrl: bool, shift: bool) {
        let path = self.songs[i].path.clone();
        if shift {
            let a = rows
                .iter()
                .position(|&r| Some(&self.songs[r].path) == self.browser.anchor.as_ref());
            let b = rows.iter().position(|&r| r == i).unwrap();
            let a = a.unwrap_or(b);
            if !ctrl {
                for s in &mut self.songs {
                    s.selected = false
                }
            }
            for &r in &rows[a.min(b)..=a.max(b)] {
                self.songs[r].selected = true
            }
        } else {
            self.browser.anchor = Some(path.clone());
            if ctrl {
                self.songs[i].selected = !self.songs[i].selected
            }
        }
        self.browser.focus = Some(path);
    }
    pub fn sort_column(&mut self, k: usize, append: bool) {
        let keys = &mut self.browser.sort;
        let old = keys.iter().position(|(key, _)| *key == k);
        let reverse = old.is_some_and(|i| !keys[i].1);
        if !append {
            keys.clear();
            keys.push((k, reverse))
        } else if let Some(i) = old {
            keys[i].1 = reverse
        } else {
            keys.push((k, false))
        }
        self.songs.sort_by(|a, b| {
            for &(key, desc) in keys.iter() {
                let c = compare(a, b, key);
                if c != Order::Equal {
                    return if desc { c.reverse() } else { c };
                }
            }
            Order::Equal
        });
    }
    pub fn status_bar(&mut self, ui: &mut Ui) {
        if let Some(w) = &self.browser.worker {
            ui.spinner();
            ui.label(format!(
                "Scanning   {} tracks   •   {} skipped",
                w.found.load(Ordering::Relaxed),
                w.skipped.load(Ordering::Relaxed)
            ));
            if ui.button("Cancel scan").clicked() {
                self.cancel_scan()
            }
            return;
        }
        let mut all = (0, 0);
        let mut checked = (0, 0, 0usize);
        for s in &self.songs {
            all.0 += s.secs;
            all.1 += s.bytes;
            if s.selected {
                checked.0 += s.secs;
                checked.1 += s.bytes;
                checked.2 += 1
            }
        }
        let hidden = checked.2
            - self
                .rows()
                .iter()
                .filter(|&&i| self.songs[i].selected)
                .count();
        ui.strong(format!(
            "{} tracks   {}   {}",
            self.songs.len(),
            duration(all.0),
            size(all.1)
        ));
        ui.separator();
        ui.colored_label(
            accent(ui),
            format!(
                "{} checked   {}   {}",
                checked.2,
                duration(checked.0),
                size(checked.1)
            ),
        );
        if hidden > 0 {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("{hidden} hidden in batch"),
            );
        }
        ui.separator();

        ui.label(&self.status);
    }
}
pub fn accent(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        TEAL
    } else {
        Color32::from_rgb(0, 100, 92)
    }
}
fn branch(
    ui: &mut Ui,
    b: &mut Browser,
    p: &Path,
    current: &Path,
    depth: usize,
    go: &mut Option<PathBuf>,
) {
    let open = b.expanded.contains(p);
    ui.horizontal(|ui| {
        ui.add_space(depth as f32 * 12.);
        if ui.small_button(if open { "−" } else { "+" }).clicked() {
            if open {
                b.expanded.remove(p);
            } else {
                b.expanded.insert(p.to_owned());
            }
        }
        classic::folder_icon(ui);
        let name = if depth == 0 {
            p.display().to_string()
        } else {
            p.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        if ui
            .add(SelectableLabel::new(current == p, name))
            .on_hover_text(p.display().to_string())
            .clicked()
        {
            *go = Some(p.to_owned())
        }
    });
    if open && depth < 40 {
        let kids = b
            .children
            .entry(p.into())
            .or_insert_with(|| {
                let mut v: Vec<_> = p
                    .read_dir()
                    .into_iter()
                    .flatten()
                    .flatten()
                    .filter(|e| {
                        e.file_type().is_ok_and(|t| t.is_dir())
                            && e.file_name() != ".groovetag-backups"
                            && (b.prefs.hidden || !e.file_name().to_string_lossy().starts_with('.'))
                    })
                    .map(|e| e.path())
                    .collect();
                v.sort();
                v
            })
            .clone();
        for child in kids {
            branch(ui, b, &child, current, depth + 1, go)
        }
    }
}
impl App {
    pub fn tree(&mut self, ui: &mut Ui) {
        let mut go = None;
        let b = &mut self.browser;
        ui.horizontal(|ui| {
            let fav = b.prefs.favorites.contains(&self.root);
            if ui
                .button(if fav { "★" } else { "☆" })
                .on_hover_text("Toggle favorite")
                .clicked()
                && !self.root.as_os_str().is_empty()
            {
                if fav {
                    b.prefs.favorites.retain(|p| p != &self.root)
                } else {
                    b.prefs.favorites.push(self.root.clone())
                }
            }
            ui.menu_button("Recent", |ui| {
                for p in &b.prefs.recent {
                    if ui.button(p.display().to_string()).clicked() {
                        go = Some(p.clone());
                        ui.close_menu()
                    }
                }
            });
            if ui.button("+ New").clicked() {
                b.show_new = true;
                b.new_name.clear()
            }
        });
        if b.show_new {
            ui.text_edit_singleline(&mut b.new_name);
            ui.horizontal(|ui| {
                if ui.button("Create").clicked() {
                    let path = self.root.join(&b.new_name);
                    if self.root.is_dir()
                        && Path::new(&b.new_name)
                            .file_name()
                            .is_some_and(|s| s == std::ffi::OsStr::new(&b.new_name))
                        && b.new_name != ".groovetag-backups"
                    {
                        match fs::create_dir(&path) {
                            Ok(()) => {
                                b.show_new = false;
                                go = Some(path)
                            }
                            Err(e) => self.status = e.to_string(),
                        }
                    } else {
                        self.status = "Enter a single folder name".into()
                    }
                }
                if ui.button("Cancel").clicked() {
                    b.show_new = false
                }
            });
        }
        ui.separator();
        ScrollArea::both().id_salt("tree").show(ui, |ui| {
            ui.label(RichText::new("PLACES").small().strong());
            let h = home();
            for (name, p) in [
                ("Home", h.clone()),
                ("Music", h.join("Music")),
                ("File system", "/".into()),
                ("Media", "/media".into()),
                ("Drives", "/run/media".into()),
                ("Mounts", "/mnt".into()),
            ] {
                if p.is_dir() && ui.selectable_label(self.root == p, name).clicked() {
                    go = Some(p)
                }
            }
            for p in &b.prefs.favorites {
                if ui
                    .selectable_label(&self.root == p, format!("★ {}", p.display()))
                    .clicked()
                {
                    go = Some(p.clone())
                }
            }
            ui.separator();
            ui.label(RichText::new("FOLDERS").small().strong());
            if !self.root.as_os_str().is_empty() {
                let parent = self.root.parent().unwrap_or(&self.root);
                branch(ui, b, parent, &self.root, 0, &mut go)
            }
        });
        if let Some(p) = go {
            self.navigate(&p)
        }
    }
    fn columns(&mut self, ui: &mut Ui) {
        let p = &mut self.browser.prefs;
        for (pos, k) in p.columns.clone().into_iter().enumerate() {
            ui.horizontal(|ui| {
                let mut show = !p.hidden_cols[k];
                if ui
                    .add_enabled(k != 0, Checkbox::new(&mut show, HEAD[k]))
                    .changed()
                {
                    p.hidden_cols[k] = !show
                }
                if ui.small_button("^").clicked() && pos > 0 {
                    p.columns.swap(pos, pos - 1)
                }
                if ui.small_button("v").clicked() && pos < 15 {
                    p.columns.swap(pos, pos + 1)
                }
                ui.add(
                    DragValue::new(&mut p.widths[k])
                        .range(42.0..=100000.)
                        .suffix(" px"),
                );
            });
        }
        if ui.button("Reset columns").clicked() {
            p.columns = (0..16).collect();
            p.widths = WIDTH;
            p.hidden_cols = [false; 16];
        }
    }
    pub fn filters(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Filter by");
            let fields = std::iter::once("All fields")
                .chain(HEAD)
                .collect::<Vec<_>>();
            ComboBox::from_id_salt("field")
                .width(92.)
                .selected_text(fields[self.browser.field])
                .show_ui(ui, |ui| {
                    for (i, name) in fields.iter().enumerate() {
                        ui.selectable_value(&mut self.browser.field, i, *name);
                    }
                });
            ui.add(
                TextEdit::singleline(&mut self.filter)
                    .id(Id::new("quick-filter"))
                    .desired_width(170.)
                    .hint_text("Filter tracks…"),
            );
            for (n, label) in ["Invert", "Hide Selected Files", "Show All"]
                .iter()
                .enumerate()
            {
                if ui.button(*label).clicked() {
                    self.select_rows(n + 2)
                }
            }
            if self.albums.filter.is_some() {
                ui.label("Album audit filter active");
            }
            ui.menu_button("Columns", |ui| self.columns(ui));
        });
    }
    pub fn table(&mut self, ui: &mut Ui) {
        let rows = self.rows();
        if rows.is_empty() {
            ui.add_space(25.);
            ui.centered_and_justified(|ui| {
                ui.label(if self.scanning() {
                    "Scanning folder…"
                } else if self.songs.is_empty() {
                    "No playable tracks here. Open a folder or include subfolders."
                } else {
                    "No matches. Choose Show all to clear filters."
                })
            });
            return;
        }
        let mut click = None;
        let mut edit = None;
        let mut movement = None;
        let mut sort = None;
        let cols: Vec<_> = self
            .browser
            .prefs
            .columns
            .iter()
            .copied()
            .filter(|&k| !self.browser.prefs.hidden_cols[k])
            .collect();
        let widths = self.browser.prefs.widths;
        let height = if self.browser.prefs.compact { 19. } else { 25. };
        let total = cols.iter().map(|&k| widths[k] + 6.).sum::<f32>() + 32.;
        ui.spacing_mut().item_spacing = vec2(0., 1.);
        ScrollArea::horizontal().id_salt("grid").show(ui, |ui| {
            ui.set_min_width(total);
            ui.horizontal(|ui| {
                let checked=rows.iter().filter(|&&i|self.songs[i].selected).count();
                let mut all=checked==rows.len();
                ui.add_space(6.);
                ui.allocate_ui_with_layout(vec2(26.,24.),Layout::left_to_right(Align::Center),|ui|{
                    let partial=checked>0&&!all; if ui.add(Checkbox::new(&mut all,"").indeterminate(partial))
                        .on_hover_text("Select or clear all listed files • Hidden files keep their selection").changed(){
                        self.check_list(&rows,all);
                    }
                });
                for &k in &cols {
                    let arrow = self
                        .browser
                        .sort
                        .iter()
                        .enumerate()
                        .find(|(_, v)| v.0 == k)
                        .map(|(n, (_, d))| format!(" {}{}", if *d { "v" } else { "^" }, n + 1))
                        .unwrap_or_default();
                    let head = ui
                        .add_sized(
                            [widths[k], 24.],
                            Button::new(format!("{}{arrow}", HEAD[k])).truncate(),
                        )
                        .on_hover_text("Sort • Shift-click to add a sort key");
                    if head.clicked() {
                        sort = Some((k, ui.input(|i| i.modifiers.shift)))
                    }
                    let (rect, drag) =
                        ui.allocate_exact_size(vec2(6., 24.), Sense::click_and_drag());
                    ui.painter().vline(
                        rect.center().x,
                        rect.y_range(),
                        ui.visuals().widgets.noninteractive.bg_stroke,
                    );
                    let drag = drag
                        .on_hover_cursor(CursorIcon::ResizeHorizontal)
                        .on_hover_text("Click to fit this column • Drag to resize");
                    if drag.clicked() {
                        let measure = |text: String, style: TextStyle| {
                            ui.painter()
                                .layout_no_wrap(text, style.resolve(ui.style()), Color32::WHITE)
                                .size()
                                .x
                        };
                        let header = measure(format!("{} ^16", HEAD[k]), TextStyle::Button) + 18.;
                        let widest = rows
                            .iter()
                            .map(|&i| {
                                measure(cell_text(&self.songs[i], k, &self.root), TextStyle::Body)
                                    + 10.
                            })
                            .fold(header.max(42.), f32::max);
                        self.browser.prefs.widths[k] = widest.ceil().min(100000.);
                    }
                    if drag.dragged() {
                        self.browser.prefs.widths[k] =
                            (widths[k] + drag.drag_delta().x).clamp(42., 100000.)
                    }
                }
            });
            ScrollArea::vertical().id_salt("rows").show_rows(
                ui,
                height,
                rows.len(),
                |ui, range| {
                    for r in range {
                        let i = rows[r];
                        let song = &mut self.songs[i];
                        let focus = self.browser.focus.as_ref() == Some(&song.path);
                        let rect = Rect::from_min_size(ui.cursor().min, vec2(total, height));
                        if song.selected || r % 2 == 0 {
                            ui.painter().rect_filled(
                                rect,
                                1.,
                                if song.selected {
                                    if ui.visuals().dark_mode {
                                        BLUE
                                    } else {
                                        if r % 2 == 0 {
                                            Color32::from_rgb(194, 251, 211)
                                        } else {
                                            Color32::from_rgb(237, 255, 242)
                                        }
                                    }
                                } else {
                                    if ui.visuals().dark_mode {
                                        ui.visuals().faint_bg_color
                                    } else {
                                        Color32::from_rgb(246, 249, 252)
                                    }
                                },
                            );
                        }
                        if focus {
                            ui.painter().rect_stroke(
                                rect,
                                1.,
                                Stroke::new(1_f32, accent(ui)),
                                StrokeKind::Inside,
                            );
                        }
                        ui.push_id(i, |ui| {
                            ui.horizontal(|ui| {
                                ui.add_space(6.);
                                ui.allocate_ui_with_layout(
                                    vec2(26., height),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        if ui.checkbox(&mut song.selected, "").changed() {
                                            self.browser.anchor = Some(song.path.clone())
                                        }
                                    },
                                );
                                for &k in &cols {
                                    let text = cell_text(song, k, &self.root);
                                    let (rect, response) = ui.allocate_exact_size(
                                        vec2(widths[k], height),
                                        Sense::click(),
                                    );
                                    let painter = ui.painter_at(rect);
                                    painter.text(
                                        pos2(rect.left() + 3., rect.center().y),
                                        Align2::LEFT_CENTER,
                                        &text,
                                        TextStyle::Body.resolve(ui.style()),
                                        ui.visuals().text_color(),
                                    );
                                    let cell = response.on_hover_text(&text);
                                    if cell.double_clicked() {
                                        edit = Some(i)
                                    } else if cell.clicked() {
                                        click = Some((i, ui.input(|s| s.modifiers)))
                                    }
                                    cell.context_menu(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(6., 4.);
                                        if ui.button("Edit this track   F5").clicked() {
                                            edit = Some(i);
                                            ui.close_menu()
                                        }
                                        if ui
                                            .button(if song.selected { "Uncheck" } else { "Check" })
                                            .clicked()
                                        {
                                            song.selected = !song.selected;
                                            ui.close_menu()
                                        }
                                        if ui.button("Batch editor   Ctrl+F4").clicked() {
                                            self.tab = 1;
                                            ui.close_menu()
                                        }
                                        if ui.button("Rename   F4").clicked() {
                                            self.tab = 0;
                                            ui.close_menu()
                                        }
                                        ui.separator();
                                        for (label, target) in [
                                            ("Move up", r.checked_sub(1)),
                                            ("Move down", (r + 1 < rows.len()).then_some(r + 1)),
                                        ] {
                                            if ui
                                                .add_enabled(target.is_some(), Button::new(label))
                                                .clicked()
                                            {
                                                movement = target.map(|t| (i, rows[t]));
                                                ui.close_menu()
                                            }
                                        }
                                    });
                                    ui.add_space(6.);
                                }
                            })
                        });
                    }
                },
            );
        });
        if let Some((k, shift)) = sort {
            self.sort_column(k, shift)
        }
        if let Some((i, j)) = movement {
            self.songs.swap(i, j);
            self.browser.sort.clear()
        }
        if let Some(i) = edit {
            self.edit_one(i, ui.ctx())
        } else if let Some((i, m)) = click {
            self.focus_row(i, &rows, m.ctrl, m.shift);
            self.inspect(i, ui.ctx())
        }
    }
    pub fn inspect(&mut self, i: usize, ctx: &eg::Context) {
        if self.cover.is_none() {
            self.texture = if self.songs[i].art {
                artwork(&self.songs[i].path)
                    .and_then(|v| texture(ctx, &v))
                    .ok()
            } else {
                None
            }
        }
    }
    pub fn edit_one(&mut self, i: usize, ctx: &eg::Context) {
        self.reset();
        self.tab = 1;
        self.browser.prefs.collapsed = false;
        self.browser.single = Some(self.songs[i].path.clone());
        self.browser.hide = false;
        for s in &mut self.songs {
            s.selected = false
        }
        self.songs[i].selected = true;
        self.edits = self.songs[i].tags.clone();
        self.extra = true;
        self.browser.focus = Some(self.songs[i].path.clone());
        self.browser.anchor = self.browser.focus.clone();
        self.inspect(i, ctx);
    }
}
impl App {
    pub fn menu(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.menu_button("File", |ui| {
                if ui.button("Open address").clicked() {
                    self.navigate(Path::new(&self.address.clone()));
                    ui.close_menu()
                }
                if ui.button("New folder").clicked() {
                    self.browser.show_new = true;
                    ui.close_menu()
                }
                if ui.button("Refresh").clicked() {
                    self.navigate(&self.root.clone());
                    ui.close_menu()
                }
                if ui.button("Quit").clicked() {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close)
                }
            });
            ui.menu_button("Edit", |ui| {
                for (n, label) in [
                    "Select visible",
                    "Clear selection",
                    "Invert visible",
                    "Hide Selected Files",
                    "Show All",
                ]
                .iter()
                .enumerate()
                {
                    if ui
                        .add_enabled(!self.scanning(), Button::new(*label))
                        .clicked()
                    {
                        self.select_rows(n);
                        ui.close_menu()
                    }
                }
            });
            let p = &mut self.browser.prefs;
            ui.menu_button("View", |ui| {
                ui.checkbox(&mut p.collapsed, "Hide tools    F8");
                ui.checkbox(&mut p.hide_folder, "Hide folder art");
                ui.checkbox(&mut p.hide_file, "Hide file art");
            });
            ui.menu_button("Playlist", |ui| {
                if ui.button("Playback and playlists…").clicked() {
                    self.player.open = true;
                    ui.close_menu();
                }
                self.player.controls(ui);
                ui.label("Track order");
                if ui.button("Sort by disc and track").clicked() {
                    self.browser.sort.clear();
                    self.sort_column(10, false);
                    self.sort_column(6, true);
                    ui.close_menu()
                }
                ui.label("Right-click a track to move it.");
            });
            ui.menu_button("Tools", |ui| {
                if ui
                    .add_enabled(!self.scanning(), Button::new("Identify tracks    F10"))
                    .clicked()
                {
                    self.open_identify();
                    ui.close_menu();
                }
                if ui
                    .add_enabled(!self.scanning(), Button::new("Archive protection…"))
                    .clicked()
                {
                    self.protection.show(&self.root);
                    ui.close_menu();
                }
                if ui.button("Album audit and artwork…").clicked() {
                    self.albums.start(&self.songs);
                    ui.close_menu();
                }
                if ui.button("ReplayGain…").clicked() {
                    self.gain.open = true;
                    ui.close_menu();
                }
                if ui.button("Convert lossless files…").clicked() {
                    self.converter.open = true;
                    ui.close_menu();
                }
                if ui.button("Format inspector and ID3…").clicked() {
                    self.player.open = true;
                    ui.close_menu();
                }
                if ui.button("Archive tools…").clicked() {
                    self.archive.open = true;
                    ui.close_menu();
                }
                for (i, label) in [
                    "Rename    F4",
                    "Multi-file    Ctrl+F4",
                    "Import    Shift+F4",
                    "Online    F9",
                ]
                .iter()
                .enumerate()
                {
                    if ui.button(*label).clicked() {
                        if i == 3 {
                            self.open_web();
                        } else {
                            self.tab = i;
                        }
                        self.browser.prefs.collapsed = false;
                        ui.close_menu()
                    }
                }
            });
            ui.menu_button("Options", |ui| {
                let p = &mut self.browser.prefs;
                if ui.checkbox(&mut p.light, "Light theme").changed() {
                    ui.ctx().set_visuals(if p.light {
                        classic::light()
                    } else {
                        Visuals::dark()
                    })
                }
                ui.checkbox(&mut p.compact, "Compact rows");
                if ui.checkbox(&mut p.hidden, "Show hidden folders").changed() {
                    self.browser.children.clear()
                }
            });
            ui.menu_button("Help", |ui| {
                self.updater.menu(ui, &mut self.browser.prefs.auto_update);
                ui.separator();
                ui.strong(concat!("GrooveTag ", env!("CARGO_PKG_VERSION")));
                if ui.button("Offline user guide").clicked() {
                    self.guide = true;
                    ui.close_menu();
                }
                ui.label("Click to inspect • Double-click or F5 to edit one");
                ui.label("Ctrl-click toggles • Shift-click selects a range");
                ui.label("Shift-click headers for multi-column sorting.");
                ui.label("Hidden checked rows are included in preview.");
                ui.hyperlink_to("Project guide", "https://github.com/Bolkarr/GrooveTag");
            });
            ui.separator();
            if ui
                .button(if self.browser.prefs.collapsed {
                    "Show Tools Bar (F8)"
                } else {
                    "Hide Tools Bar (F8)"
                })
                .clicked()
            {
                self.browser.prefs.collapsed ^= true
            }
        });
    }
}
impl Browser {
    pub fn manual_order(&mut self) {
        self.sort.clear()
    }
}
