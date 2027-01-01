mod folders;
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
    pub shallow: bool,
    pub rollback: bool,
    pub write_workers: usize,
    pub preserve_time: bool,
    pub retain: bool,
    cache_enabled: bool,
    scan_workers: usize,
    art_mb: usize,
    searches: Vec<(usize, String)>,
    pub auto_update: bool,
    pub clean_image: Option<(PathBuf, [u8; 32])>,
    pub undo: Vec<Undo>,
    pub exports: std::collections::BTreeMap<String, convert::Profile>,
    pub profiles: [std::collections::BTreeMap<String, String>; 2],
    pub history: [Vec<String>; 2],
    pub last: PathBuf,
    pub recent: Vec<PathBuf>,
    pub favorites: Vec<PathBuf>,
    pub light: bool,
    pub compact: bool,
    pub hidden: bool,
    pub sidebar: f32,
    pub places_height: f32,
    pub size: Option<[f32; 2]>,
    pub pos: Option<[f32; 2]>,
    columns: Vec<usize>,
    widths: [f32; 16],
    hidden_cols: [bool; 16],
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            shallow: false,
            rollback: false,
            write_workers: 8,
            preserve_time: false,
            retain: false,
            cache_enabled: true,
            scan_workers: convert::cpu_count().min(4),
            art_mb: 24,
            searches: vec![],
            undo: vec![],
            auto_update: true,
            clean_image: None,
            exports: Default::default(),
            profiles: Default::default(),
            history: Default::default(),
            last: PathBuf::new(),
            recent: vec![],
            favorites: vec![],
            light: true,
            compact: true,
            hidden: false,
            sidebar: 380.,
            places_height: 132.,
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
fn downloads_dir(home: &Path) -> PathBuf {
    let config = Prefs::path();
    let dirs = config
        .parent()
        .and_then(Path::parent)
        .unwrap()
        .join("user-dirs.dirs");
    if let Ok(text) = fs::read_to_string(dirs) {
        for line in text.lines() {
            if let Some(value) = line.trim().strip_prefix("XDG_DOWNLOAD_DIR=") {
                let value = value.trim_matches('"');
                if let Some(relative) = value.strip_prefix("$HOME/") {
                    return home.join(relative);
                }
                if Path::new(value).is_absolute() {
                    return value.into();
                }
            }
        }
    }
    home.join("Downloads")
}
impl Prefs {
    pub(crate) fn path() -> PathBuf {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home().join(".config"))
            .join("groovetag/browser.json")
    }
    pub fn read() -> Self {
        Self::read_at(&Self::path())
    }
    fn read_at(path: &Path) -> Self {
        let raw = fs::read(path).unwrap_or_default();
        let mut p: Self = serde_json::from_slice(&raw).unwrap_or_else(|_| {
            #[derive(serde::Deserialize, Default)]
            struct Legacy {
                favorites: Vec<PathBuf>,
            }
            Self {
                favorites: serde_json::from_slice::<Legacy>(&raw)
                    .unwrap_or_default()
                    .favorites,
                ..Self::default()
            }
        });
        let favorites = path.with_file_name("favorites.json");
        match fs::read(&favorites) {
            Ok(data) => {
                if let Ok(paths) = serde_json::from_slice(&data) {
                    p.favorites = paths;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && !p.favorites.is_empty() => {
                if let Err(e) = Self::persist(&favorites, &p.favorites) {
                    eprintln!("Cannot migrate favorites: {e}");
                }
            }
            _ => {}
        }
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
        Self::persist(&Self::path(), self)
    }
    fn persist(path: &Path, value: &impl serde::Serialize) -> Result<()> {
        use std::io::Write;
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(&serde_json::to_vec_pretty(value)?)?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        fs::File::open(dir)?.sync_all()?;
        Ok(())
    }
}
struct Worker {
    shallow: bool,
    stop: Arc<AtomicBool>,
    found: Arc<AtomicUsize>,
    skipped: Arc<AtomicUsize>,
    result: Receiver<Result<(Vec<Song>, usize, usize, bool)>>,
    root: PathBuf,
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
#[derive(Default)]
pub struct Browser {
    pub recovery_notice: bool,
    projection: Option<Arc<(Vec<usize>, Vec<TreeRow>)>>,
    clearing: Option<Receiver<Result<()>>>,
    thumbnails: std::collections::VecDeque<(PathBuf, [u64; 4], TextureHandle)>,
    pub watch: watch::Watch,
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
    folders: folders::Folders,
    sort: Vec<(usize, bool)>,
    new_name: String,
    pub show_new: bool,
    pub skipped: usize,
    folded: HashSet<PathBuf>,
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
    let text = if k == 0 {
        s.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    } else {
        value(s, k, root)
    }
    .replace(['\n', '\r'], " ");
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
// Folder ranges index the filtered track list. Collapsing a branch only hides
// its rows, so the same selection can be used by the editor and preview.
enum TreeRow {
    Folder {
        path: PathBuf,
        depth: usize,
        span: std::ops::Range<usize>,
    },
    Track {
        position: usize,
        depth: usize,
    },
}
fn indent(depth: usize) -> f32 {
    (depth as f32 * 18.).min(180.)
}

impl App {
    pub fn open_startup_folder(&mut self, p: &Path) {
        self.open_folder(
            p,
            self.browser.prefs.last == p && self.browser.prefs.shallow,
        )
    }
    pub fn up_folder(&mut self) {
        let path = self
            .browser
            .worker
            .as_ref()
            .map(|w| &w.root)
            .unwrap_or(&self.root);
        if let Some(parent) = path.parent().map(Path::to_owned) {
            self.open_folder(&parent, true)
        }
    }
    pub fn navigate(&mut self, p: &Path) {
        let shallow = p == self.root && self.browser.prefs.shallow;
        self.open_folder(p, shallow)
    }
    fn open_folder(&mut self, p: &Path, shallow: bool) {
        self.browser.worker = None;
        self.browser.after_write = false;
        if p.as_os_str().is_empty() {
            self.status = "Enter a folder path".into();
            return;
        }
        let root = match p.canonicalize() {
            Ok(r) if r.is_dir() => r,
            _ => {
                self.status = format!("Cannot open {}", p.display());
                self.address = self.root.display().to_string();
                return;
            }
        };
        let shallow = shallow || folders::navigation_root(&root);
        let (tx, result) = channel();
        let worker = Worker {
            shallow,
            stop: Arc::default(),
            found: Arc::default(),
            skipped: Arc::default(),
            result,
            root: root.clone(),
        };
        let (stop, found, errors) = (
            worker.stop.clone(),
            worker.found.clone(),
            worker.skipped.clone(),
        );
        let cache = if self.browser.prefs.cache_enabled && self.browser.clearing.is_none() {
            library::cache::location()
        } else {
            None
        };
        let workers = self
            .browser
            .prefs
            .scan_workers
            .clamp(1, convert::cpu_count().min(8));
        std::thread::spawn(move || {
            let result = if shallow {
                let mut songs = Vec::new();
                let mut skipped = 0;
                library::scan(&root, false, &mut songs, &mut skipped, &|n, e| {
                    found.store(n, Ordering::Relaxed);
                    errors.store(e, Ordering::Relaxed);
                    !stop.load(Ordering::Relaxed)
                })
                .map(|_| (songs, skipped, 0))
            } else {
                library::cache::browse(&root, cache.as_deref(), workers, &stop, |n, e| {
                    found.store(n, Ordering::Relaxed);
                    errors.store(e, Ordering::Relaxed);
                })
            }
            .map(|(mut songs, skipped, hits)| {
                songs.sort_by(|a, b| {
                    a.path
                        .parent()
                        .cmp(&b.path.parent())
                        .then_with(|| a.path.cmp(&b.path))
                });
                (songs, skipped, hits, recovery::pending(&root))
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
        self.status = "Scan cancelled".into()
    }
    pub fn finish_scan(&mut self, ctx: &eg::Context) {
        if let Some(rx) = &self.browser.clearing {
            match rx.try_recv() {
                Ok(r) => {
                    self.status = match r {
                        Ok(()) => "Metadata cache cleared".into(),
                        Err(e) => format!("Cache clear failed • {e}"),
                    };
                    self.browser.clearing = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100))
                }
                Err(_) => self.browser.clearing = None,
            }
        }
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
            Ok((songs, skipped, hits, pending)) => {
                let last = if self.browser.after_write {
                    Some(self.status.clone())
                } else {
                    None
                };
                let previous = self.browser.focus.clone();
                self.install(w.root.clone(), songs, skipped);
                self.browser.prefs.shallow = w.shallow;
                self.browser.recovery_notice = pending;
                if hits > 0 {
                    self.status.push_str(&format!(" • {hits} cached"));
                }
                if last.is_some() {
                    if !self.recheck.is_empty() {
                        for song in &mut self.songs {
                            song.selected = self.recheck.contains(&song.path);
                        }
                    }
                    self.recheck.clear();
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
        self.browser.projection = None;
        self.songs = songs;
        self.albums = Default::default();
        self.address = root.display().to_string();
        if self.root != root {
            self.browser.folded.clear();
        }
        let watching = self.root == root && self.browser.watch.enabled;
        self.browser.watch = Default::default();
        self.browser.watch.enabled = watching;
        self.root = root.clone();
        let b = &mut self.browser;
        b.hide = false;
        b.focus = None;
        b.anchor = None;
        b.skipped = skipped;
        b.sort = vec![(0, false)];
        b.folders.locate(&root);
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
        self.browser.projection = None;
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
            let folder = a.path.parent().cmp(&b.path.parent());
            if folder != Order::Equal {
                return folder;
            }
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
        let hidden = if self.unfiltered() || checked.2 == 0 {
            0
        } else {
            checked.2
                - self
                    .rows()
                    .iter()
                    .filter(|&&i| self.songs[i].selected)
                    .count()
        };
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

        if self.browser.recovery_notice && ui.button("Interrupted save • Review backups").clicked()
        {
            self.open_recovery();
        }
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
                let mut paths = b.prefs.favorites.clone();
                if fav {
                    paths.retain(|p| p != &self.root);
                } else {
                    paths.push(self.root.clone());
                }
                match Prefs::persist(&Prefs::path().with_file_name("favorites.json"), &paths) {
                    Ok(()) => b.prefs.favorites = paths,
                    Err(e) => self.status = format!("Cannot save favorites • {e}"),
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
            if ui
                .button("Root /")
                .on_hover_text("Show the system tree without changing the file list")
                .clicked()
            {
                b.folders.top();
            }
            if ui
                .button("Current")
                .on_hover_text("Reveal the open folder in the tree")
                .clicked()
            {
                b.folders.locate(&self.root);
            }
            if ui.button("Refresh tree").clicked() {
                b.folders.refresh();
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
        ui.spacing_mut().scroll = eg::style::ScrollStyle::solid();
        let max = (ui.available_height() - 96.).max(52.);
        let height = b.prefs.places_height.clamp(52., max);
        ScrollArea::vertical()
            .max_height(height)
            .auto_shrink([false, false])
            .id_salt("places")
            .show(ui, |ui| {
                ui.label(RichText::new("PLACES").small().strong());
                let h = home();
                let downloads = downloads_dir(&h);
                let links = [
                    (String::from("Home"), &h),
                    (String::from("Downloads"), &downloads),
                ];
                for (name, path) in links.into_iter().chain(
                    b.prefs
                        .favorites
                        .iter()
                        .map(|p| (format!("★ {}", p.display()), p)),
                ) {
                    let button = Button::new(name)
                        .selected(&self.root == path)
                        .frame(false)
                        .truncate();
                    ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
                        if ui
                            .add(button)
                            .on_hover_text(path.display().to_string())
                            .clicked()
                        {
                            go = Some(path.clone());
                        }
                    });
                }
            });
        let (rect, handle) = ui.allocate_exact_size(vec2(ui.available_width(), 7.), Sense::drag());
        let handle = handle.on_hover_cursor(CursorIcon::ResizeVertical);
        if handle.dragged() {
            b.prefs.places_height = (height + ui.input(|i| i.pointer.delta().y)).clamp(52., max);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.center().y,
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
        ui.painter().rect_filled(
            Rect::from_center_size(rect.center(), vec2(50., 4.)),
            2.,
            ui.style().interact(&handle).fg_stroke.color,
        );
        b.folders.update(ui.ctx(), &self.root, b.prefs.hidden);
        b.folders.show(ui, &self.root, &mut go);
        if let Some(p) = go {
            self.navigate(&p)
        }
    }
    pub fn columns(&mut self, ui: &mut Ui) {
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
                if ui.button("^").clicked() && pos > 0 {
                    p.columns.swap(pos, pos - 1)
                }
                if ui.button("v").clicked() && pos < 15 {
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
            if self.albums.filter.is_some() {
                ui.label("Album audit filter active");
            }
            ui.menu_button("Saved searches", |ui| {
                let item = (self.browser.field, self.filter.clone());
                let saved = &mut self.browser.prefs.searches;
                if ui
                    .add_enabled(
                        !item.1.trim().is_empty() && !saved.contains(&item),
                        Button::new("Save current filter"),
                    )
                    .clicked()
                {
                    saved.insert(0, item);
                }
                let mut remove = None;
                ScrollArea::vertical().max_height(250.).show(ui, |ui| {
                    for (i, (field, text)) in saved.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if ui.button("Remove").clicked() {
                                remove = Some(i);
                            }
                            if let Some(label) = fields.get(*field) {
                                if ui.button(format!("{label} • {text}")).clicked() {
                                    self.browser.field = *field;
                                    self.filter = text.clone();
                                    self.browser.hide = false;
                                    self.albums.filter = None;
                                    ui.close_menu();
                                }
                            }
                        });
                    }
                });
                if let Some(i) = remove {
                    saved.remove(i);
                }
            });
            if self.browser.watch.menu(ui) {
                self.navigate(&self.root.clone());
            }
        });
    }
    // Parent paths sort before their descendants, even for a descending tag sort.
    fn project_tree(
        &self,
        rows: &[usize],
        folder: &Path,
        depth: usize,
        span: std::ops::Range<usize>,
        out: &mut Vec<TreeRow>,
    ) {
        let mut pos = span.start;
        while pos < span.end {
            let path = &self.songs[rows[pos]].path;
            let child = path
                .parent()
                .and_then(|p| p.strip_prefix(folder).ok())
                .and_then(|p| p.components().next());
            if let Some(child) = child {
                let path = folder.join(child);
                let end = pos
                    + rows[pos..span.end]
                        .partition_point(|&i| self.songs[i].path.starts_with(&path));
                let span = pos..end;
                out.push(TreeRow::Folder {
                    path: path.clone(),
                    depth,
                    span: span.clone(),
                });
                if !self.browser.folded.contains(&path) {
                    self.project_tree(rows, &path, depth + 1, span, out);
                }
                pos = end;
            } else {
                out.push(TreeRow::Track {
                    position: pos,
                    depth,
                });
                pos += 1;
            }
        }
    }
    fn folder_row(
        &mut self,
        ui: &mut Ui,
        path: &Path,
        depth: usize,
        rows: &[usize],
        height: f32,
        total: f32,
    ) {
        let checked = rows.iter().filter(|&&i| self.songs[i].selected).count();
        let mut all = checked == rows.len();
        let folded = self.browser.folded.contains(path);
        let rect = Rect::from_min_size(ui.cursor().min, vec2(total, height));
        ui.painter()
            .rect_filled(rect, 0., ui.visuals().widgets.inactive.bg_fill);
        ui.push_id(path,|ui|ui.horizontal(|ui|{
            ui.set_height(height);
            ui.add_space(6.);
            ui.allocate_ui_with_layout(vec2(26.,height),Layout::left_to_right(Align::Center),|ui|{
                if ui.add(Checkbox::new(&mut all,"").indeterminate(checked>0&&checked<rows.len()))
                .on_hover_text("Select or clear matching tracks in this folder and all its subfolders").changed(){
                    self.check_list(rows,all);
                }
            });
            ui.add_space(indent(depth));
            let toggle=ui.add_sized([22.,height],Button::new(if folded{"+"}else{"−"}).frame(false));
            classic::folder_icon(ui);
            ui.add_space(6.);
            let name=path.file_name().unwrap_or_default().to_string_lossy();
            let label=ui.add(Label::new(RichText::new(format!("{name}    {checked} / {} checked",rows.len())).strong()).truncate().sense(Sense::click())).on_hover_text(path.display().to_string());
            if toggle.clicked()||label.clicked(){
                self.browser.projection=None;if folded{self.browser.folded.remove(path);}else{self.browser.folded.insert(path.to_owned());}
            }
        }));
    }
    fn unfiltered(&self) -> bool {
        self.filter.is_empty() && !self.browser.hide && self.albums.filter.is_none()
    }
    fn projected(&mut self) -> Arc<(Vec<usize>, Vec<TreeRow>)> {
        // Only cache the complete folder layout. Selection counts remain live.
        let full = self.unfiltered();
        if full {
            if let Some(view) = &self.browser.projection {
                if view.0.len() == self.songs.len() {
                    return view.clone();
                }
            }
        }
        let rows = if full {
            (0..self.songs.len()).collect()
        } else {
            self.rows()
        };
        let mut tree = Vec::with_capacity(rows.len());
        self.project_tree(&rows, &self.root, 0, 0..rows.len(), &mut tree);
        let view = Arc::new((rows, tree));
        if full {
            self.browser.projection = Some(view.clone());
        }
        view
    }
    pub fn table(&mut self, ui: &mut Ui) {
        if self.browser.prefs.shallow && !self.scanning() {
            let mut go = None;
            ui.horizontal_wrapped(|ui| {
                ui.strong("Current folder only");
                if !folders::navigation_root(&self.root)
                    && ui.button("Load all subfolders").clicked()
                {
                    go = Some(self.root.clone());
                }
            });
            match self.browser.folders.immediate(&self.root) {
                Some(Ok(dirs)) => {
                    let height = if self.songs.is_empty() {
                        ui.available_height()
                    } else {
                        ui.available_height() * 0.35
                    };
                    ScrollArea::vertical()
                        .id_salt(("child-dirs", &self.root))
                        .max_height(height)
                        .show_rows(ui, 22., dirs.len(), |ui, range| {
                            for i in range {
                                let path = &dirs[i];
                                ui.horizontal(|ui| {
                                    classic::folder_icon(ui);
                                    if ui
                                        .selectable_label(
                                            false,
                                            path.file_name()
                                                .unwrap_or_default()
                                                .to_string_lossy()
                                                .as_ref(),
                                        )
                                        .clicked()
                                    {
                                        go = Some(path.clone())
                                    }
                                });
                            }
                        });
                }
                Some(Err(e)) => {
                    ui.label(e);
                }
                None => {
                    ui.label("Loading folders…");
                }
            }
            if let Some(path) = go {
                self.open_folder(&path, false);
                return;
            }
            if self.songs.is_empty()
                && self
                    .browser
                    .folders
                    .immediate(&self.root)
                    .is_some_and(|r| r.as_ref().is_ok_and(|dirs| !dirs.is_empty()))
            {
                return;
            }
            ui.separator();
        }
        let view = self.projected();
        let (rows, tree) = view.as_ref();
        if rows.is_empty() {
            ui.add_space(25.);
            ui.centered_and_justified(|ui| {
                ui.label(if self.scanning() {
                    "Scanning folder…"
                } else if self.songs.is_empty() && self.browser.prefs.shallow {
                    "No tracks directly in this folder."
                } else if self.songs.is_empty() {
                    "No playable tracks in this folder or its subfolders."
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
                                    + 10. + if k==0{indent(self.songs[i].path.strip_prefix(&self.root).unwrap_or(&self.songs[i].path).components().count().saturating_sub(1))}else{0.}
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
                tree.len(),
                |ui, range| {
                    for index in range {
                        let (r,depth)=match &tree[index]{
                            TreeRow::Folder{path,depth,span}=>{
                                self.folder_row(ui,path,*depth,&rows[span.clone()],height,total);
                                continue;
                            }
                            TreeRow::Track{position,depth}=>(*position,*depth)
                        };
                        let i = rows[r];
                        let neighbor=|target:usize|self.songs[rows[target]].path.parent()==self.songs[i].path.parent();
                        let up=r.checked_sub(1).filter(|&j|neighbor(j));
                        let down=(r+1<rows.len()).then_some(r+1).filter(|&j|neighbor(j));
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
                                        pos2(rect.left() + 3. + if k==0{indent(depth).min((widths[k]-38.).max(0.))}else{0.}, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        &text,
                                        TextStyle::Body.resolve(ui.style()),
                                        ui.visuals().text_color(),
                                    );
                                    let cell = response.on_hover_text(if k==0{song.path.display().to_string()}else{text});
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
                                            ("Move up", up),
                                            ("Move down", down),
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
            if m.shift {
                let visible: Vec<_> = tree
                    .iter()
                    .filter_map(|row| match row {
                        TreeRow::Track { position, .. } => Some(rows[*position]),
                        _ => None,
                    })
                    .collect();
                self.focus_row(i, &visible, m.ctrl, true);
            } else {
                self.focus_row(i, &rows, m.ctrl, false);
            }
            self.inspect(i, ui.ctx())
        }
    }
    pub fn inspect(&mut self, i: usize, ctx: &eg::Context) {
        if self.cover.is_none() {
            self.texture = if self.songs[i].art {
                let song = &self.songs[i];
                let thumbs = &mut self.browser.thumbnails;
                let budget = self.browser.prefs.art_mb.min(256) * 1024 * 1024;
                let item = thumbs
                    .iter()
                    .position(|(path, v, _)| path == &song.path && *v == song.version)
                    .and_then(|pos| thumbs.remove(pos))
                    .map(|(_, _, tex)| tex)
                    .or_else(|| artwork(&song.path).and_then(|v| texture(ctx, &v)).ok());
                if let Some(tex) = &item {
                    if tex.byte_size() <= budget {
                        thumbs.push_front((song.path.clone(), song.version, tex.clone()));
                        thumbs.truncate(256);
                        let mut used = 0;
                        thumbs.retain(|(_, _, t)| {
                            used += t.byte_size();
                            used <= budget
                        });
                    }
                }
                item
            } else {
                None
            }
        }
    }
    pub fn edit_one(&mut self, i: usize, ctx: &eg::Context) {
        self.reset();
        self.tab = 1;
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
    pub(crate) fn restart_button(&mut self, ui: &mut Ui, idle: bool) {
        if self.updater.installed
            && ui
                .add_enabled(idle && !self.scanning(), Button::new("Restart now"))
                .clicked()
        {
            match self.updater.restart(&self.root) {
                Ok(()) => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
                Err(e) => self.updater.status = format!("{e:#}"),
            }
        }
    }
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
                if ui.button("Batch timed lyrics…").clicked() {
                    self.batch_lrc.open = true;
                    ui.close_menu();
                }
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
                    self.albums.start(&self.songs, &self.root);
                    ui.close_menu();
                }
                if ui.button("ReplayGain…").clicked() {
                    self.open_gain();
                    ui.close_menu();
                }
                if ui.button("Convert lossless files…").clicked() {
                    self.open_convert();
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
                ui.separator();
                ui.strong("File safety");
                ui.checkbox(&mut p.rollback,"Roll back batch on error or Stop").on_hover_text("All files in the batch, including renames. Recovery stops for externally changed files.");
                ui.checkbox(&mut p.preserve_time,"Preserve file modification times");
                ui.checkbox(&mut p.retain,"Keep originals for F9 and To files (Undo)");

                ui.separator();
                ui.checkbox(&mut p.cache_enabled, "Cache metadata on disk")
                    .on_hover_text(
                    "Stores local paths and tags, including lyrics. Disable and refresh to bypass.",
                );
                if ui
                    .add_enabled(
                        self.browser.worker.is_none() && self.browser.clearing.is_none(),
                        Button::new("Clear metadata cache"),
                    )
                    .clicked()
                {
                    if let Some(path) = library::cache::location() {
                        let (tx, rx) = channel();
                        self.browser.clearing = Some(rx);
                        std::thread::spawn(move || {
                            let _ = tx.send(library::cache::clear(&path));
                        });
                    }
                }
                ui.horizontal(|ui| {
                    ui.label("Parallel tag writes");
                    ui.add(DragValue::new(&mut p.write_workers).range(1..=16));
                });
                ui.horizontal(|ui| {
                    ui.label("Scan workers");
                    ui.add(
                        DragValue::new(&mut p.scan_workers).range(1..=convert::cpu_count().min(8)),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Thumbnail cache (MiB)");
                    if ui
                        .add(DragValue::new(&mut p.art_mb).range(0..=256))
                        .changed()
                    {
                        self.browser.thumbnails.clear();
                    }
                });

                if ui.checkbox(&mut p.hidden, "Show hidden folders").changed() {
                    self.browser.folders.refresh()
                }
            });
            ui.menu_button("Help", |ui| {
                self.updater.menu(ui, &mut self.browser.prefs.auto_update);self.restart_button(ui,true);
                ui.separator();
                ui.strong(concat!("GrooveTag ", env!("CARGO_PKG_VERSION")));
                if ui.button("Offline user guide").clicked() {
                    self.guide = true;
                    ui.close_menu();
                }
                ui.hyperlink_to("Project guide", "https://github.com/Bolkarr/GrooveTag");
            });
        });
    }
}
impl Browser {
    pub fn manual_order(&mut self) {
        self.sort.clear()
    }
}

#[test]
fn country_folder_tree() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("Country");
    fs::create_dir(&root)?;
    let source = tmp.path().join("source.flac");
    assert!(std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=0.1",
            "-metadata",
            "genre=Rock",
            "-metadata",
            "title=Keep"
        ])
        .arg(&source)
        .status()?
        .success());
    for dir in [
        "A/Album/CD 1",
        "A/Album/CD 2",
        "A/Second",
        "B/Album",
        ".groovetag-backups",
        "",
    ] {
        fs::create_dir_all(root.join(dir))?;
        fs::copy(&source, root.join(dir).join("01.flac"))?;
    }
    std::os::unix::fs::symlink(&root, root.join("cycle"))?;
    let mut app = App::default();
    app.navigate(&root);
    let ctx = eg::Context::default();
    let start = std::time::Instant::now();
    while app.scanning() {
        app.finish_scan(&ctx);
        ensure!(start.elapsed().as_secs() < 20, "scan timed out");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(app.songs.len(), 5);
    app.sort_column(0, false);
    let all = app.projected();
    assert!(Arc::ptr_eq(&all, &app.projected()));
    app.filter = "absent".into();
    assert!(app.projected().0.is_empty());
    app.filter.clear();
    app.sort_column(1, false);
    assert!(!Arc::ptr_eq(&all, &app.projected()));
    let rows = app.rows();
    let mut tree = vec![];
    app.project_tree(&rows, &root, 0, 0..rows.len(), &mut tree);
    assert_eq!(
        tree.iter()
            .filter(|r| matches!(r, TreeRow::Track { depth: 3, .. }))
            .count(),
        2
    );
    app.browser.folded.insert(root.join("A/Album"));
    tree.clear();
    app.project_tree(&rows, &root, 0, 0..rows.len(), &mut tree);
    let span = tree
        .iter()
        .find_map(|r| match r {
            TreeRow::Folder { path, span, .. } if path == &root.join("A/Album") => {
                Some(span.clone())
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(span.len(), 2);
    assert_eq!(
        tree.iter()
            .filter(|r| matches!(r, TreeRow::Track { .. }))
            .count(),
        3
    );
    app.check_list(&rows[span], true);
    assert_eq!(app.songs.iter().filter(|s| s.selected).count(), 2);
    app.filter = "CD 1".into();
    assert_eq!(app.rows().len(), 1);
    app.check_list(&app.rows(), false);
    assert_eq!(app.songs.iter().filter(|s| s.selected).count(), 1);
    app.filter.clear();
    app.check_list(&app.rows(), true);
    app.tab = 1;
    app.enabled[4] = true;
    app.edits[4] = "Country".into();
    let jobs = app.plan()?;
    assert_eq!(jobs.len(), 5);
    for job in jobs {
        assert_eq!(job.tags[4], "Country");
        assert_eq!(job.tags[1], "Keep");
        assert_eq!(job.dest, job.song.path);
    }
    Ok(())
}

#[test]
fn saved_filter_compatibility() -> Result<()> {
    let mut old: Prefs = serde_json::from_str("{}")?;
    assert!(old.searches.is_empty());
    old.searches.push((2, "Björk".into()));
    let saved: Prefs = serde_json::from_slice(&serde_json::to_vec(&old)?)?;
    assert_eq!(old.searches, saved.searches);
    Ok(())
}

#[test]
#[ignore = "generated 10k-file performance benchmark"]
fn library_benchmark() -> Result<()> {
    use std::time::{Duration, Instant};
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("Music");
    let source = temp.path().join("tone.flac");
    ensure!(
        std::process::Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=duration=0.02",
                "-metadata",
                "artist=Björk",
                "-metadata",
                "album=Sample",
                "-metadata",
                "title=Music"
            ])
            .arg(&source)
            .status()?
            .success(),
        "fixture"
    );
    let bytes = fs::read(source)?;
    for i in 0..10000 {
        let dir = root.join(format!("Album {}", i / 100));
        if i % 100 == 0 {
            fs::create_dir_all(&dir)?;
        }
        fs::write(dir.join(format!("Song {i}.flac")), &bytes)?;
    }
    let ctx = eg::Context::default();
    let mut app = App::default();
    for pass in 0..4 {
        if pass == 3 {
            fs::write(root.join("new.flac"), &bytes)?;
        }
        let now = Instant::now();
        app.navigate(&root);
        while app.scanning() {
            app.finish_scan(&ctx);
            ensure!(now.elapsed() < Duration::from_secs(90), "timeout");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(app.songs.len(), 10000 + usize::from(pass == 3));
        println!("pass {pass}: {:?} {}", now.elapsed(), app.status);
        if pass > 0 {
            assert_eq!(app.songs.iter().filter(|s| s.was_cached()).count(), 10000);
        }
    }
    app.songs.truncate(10000);
    for _ in 0..9 {
        app.songs.extend_from_within(0..10000);
    }
    for term in ["absent", "björk", "music", "absent"] {
        app.filter = term.into();
        let now = Instant::now();
        let n = app.rows().len();
        println!("filter {term}: {:?} {n}", now.elapsed());
        assert_eq!(n, if term == "absent" { 0 } else { 100000 });
    }
    Ok(())
}

#[test]
fn thumbnail_reuse_and_replacement() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("cover.flac");
    ensure!(
        std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "sine=duration=0.1"])
            .arg(&path)
            .status()?
            .success(),
        "fixture"
    );
    let ctx = eg::Context::default();
    let mut app = App::default();
    for edge in [48, 96] {
        let mut b = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(edge, edge).write_to(&mut b, image::ImageFormat::Png)?;
        let song = read(&path)?;
        apply(
            tmp.path(),
            &Job {
                tags: song.tags.clone(),
                song,
                dest: path.clone(),
                target: None,
            },
            Some(b.get_ref()),
        )?;
        app.songs = vec![read(&path)?];
        app.inspect(0, &ctx);
        let tex = app.texture.as_ref().unwrap();
        assert!(tex.name().starts_with(&edge.to_string()));
        let id = tex.id();
        app.inspect(0, &ctx);
        assert_eq!(id, app.texture.as_ref().unwrap().id());
    }
    app.browser.prefs.art_mb = 0;
    app.browser.thumbnails.clear();
    app.inspect(0, &ctx);
    assert!(app.browser.thumbnails.is_empty());
    Ok(())
}

#[test]
fn places_survive_restart_before_old_window_exits() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let settings = dir.path().join("browser.json");
    fs::write(
        &settings,
        br#"{"favorites":["/mnt/old"],"columns":"legacy","hide_file":true}"#,
    )?;
    let old = Prefs::read_at(&settings);
    assert_eq!(old.favorites, [PathBuf::from("/mnt/old")]);
    let fav = dir.path().join("favorites.json");
    Prefs::persist(&fav, &vec!["/mnt/new"])?;
    Prefs::persist(&settings, &old)?;
    assert_eq!(
        Prefs::read_at(&settings).favorites,
        [PathBuf::from("/mnt/new")]
    );
    Prefs::persist(&fav, &Vec::<String>::new())?;
    assert!(Prefs::read_at(&settings).favorites.is_empty());
    Ok(())
}
