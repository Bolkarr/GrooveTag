// Navigation reads directory names only. It never schedules a music scan.
use super::*;
type Listing = Result<Vec<PathBuf>, String>;

#[derive(Default)]
pub(super) struct Folders {
    expanded: HashSet<PathBuf>,
    listings: HashMap<PathBuf, Listing>,
    pending: HashMap<PathBuf, Receiver<Listing>>,
    rows: Vec<(usize, PathBuf)>,
    reveal: bool,
    top: bool,
    initialized: bool,
    ready: bool,
}

fn children(path: &Path, hidden: bool) -> Listing {
    let mut entries: Vec<_> = path
        .read_dir()
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            name != ".groovetag-backups"
                && (hidden || !name.to_string_lossy().starts_with('.'))
                && e.file_type().is_ok_and(|kind| kind.is_dir())
        })
        .map(|e| e.path())
        .collect();
    entries.sort();
    Ok(entries)
}

impl Folders {
    pub fn locate(&mut self, path: &Path) {
        self.initialized = true;
        self.expanded.insert("/".into());
        for p in path.ancestors().filter(|p| p.is_absolute()) {
            self.expanded.insert(p.into());
            if p == path
                || self.listings.get(p).is_some_and(|r| {
                    r.as_ref()
                        .map_or(true, |v| !v.iter().any(|c| path.starts_with(c)))
                })
            {
                self.listings.remove(p);
                self.pending.remove(p);
            }
        }
        self.reveal = true;
        self.rows.clear();
    }
    pub fn top(&mut self) {
        self.expanded.insert("/".into());
        self.rows.clear();
        self.reveal = false;
        self.top = true;
    }
    pub fn refresh(&mut self) {
        self.listings.clear();
        self.pending.clear();
        self.rows.clear();
        self.reveal = true;
    }
    fn rebuild(&mut self, current: &Path) {
        self.rows.clear();
        self.ready = false;
        let mut stack = vec![(0, PathBuf::from("/"))];
        while let Some((depth, p)) = stack.pop() {
            if self.expanded.contains(&p) {
                // Include the active path even when its parent cannot be listed.
                let next = current
                    .strip_prefix(&p)
                    .ok()
                    .and_then(|r| r.iter().next())
                    .map(|n| p.join(n));
                if let Some(Ok(kids)) = self.listings.get(&p) {
                    if let Some(child) = next.filter(|n| kids.binary_search(n).is_err()) {
                        stack.push((depth + 1, child));
                    }
                    stack.extend(kids.iter().rev().map(|c| (depth + 1, c.clone())));
                } else if let Some(child) = next {
                    stack.push((depth + 1, child));
                }
            }
            self.rows.push((depth, p));
        }
    }
    pub fn update(&mut self, ctx: &eg::Context, current: &Path, hidden: bool) {
        if !self.initialized {
            self.initialized = true;
            self.expanded.insert("/".into());
        }
        self.pending.retain(|p, rx| {
            let result = match rx.try_recv() {
                Ok(result) => result,
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Err(_) => Err("Folder reader stopped".into()),
            };
            self.listings.insert(p.clone(), result);
            self.rows.clear();
            false
        });
        if self.rows.is_empty() {
            self.rebuild(current)
        }
        if !self.ready && self.pending.len() < 3 {
            self.ready = true;
            for p in current
                .ancestors()
                .chain(self.rows.iter().map(|(_, p)| p.as_path()))
            {
                if self.pending.len() >= 3 {
                    self.ready = false;
                    break;
                }
                if !p.is_absolute()
                    || (!self.expanded.contains(p) && p != current)
                    || self.pending.contains_key(p)
                    || self.listings.contains_key(p)
                {
                    continue;
                }
                let (tx, rx) = channel();
                let path = p.to_owned();
                let repaint = ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(children(&path, hidden));
                    repaint.request_repaint();
                });
                self.pending.insert(p.into(), rx);
            }
        }
    }
    pub fn show(&mut self, ui: &mut Ui, current: &Path, go: &mut Option<PathBuf>) {
        let height = ui.spacing().interact_size.y.max(20.);
        let mut area = ScrollArea::both()
            .id_salt("system-folders")
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.top) {
            area = area.scroll_offset(eg::Vec2::ZERO);
        } else if self.reveal {
            if let Some(index) = self.rows.iter().position(|(_, p)| p == current) {
                area = area.vertical_scroll_offset(
                    (index as f32 * (height + ui.spacing().item_spacing.y)
                        - ui.available_height() * 0.4)
                        .max(0.),
                );
            }
            self.reveal = !self.pending.is_empty();
        }
        let mut changed = false;
        area.show_rows(ui, height, self.rows.len(), |ui, range| {
            for i in range {
                let (depth, p) = &self.rows[i];
                let open = self.expanded.contains(p);
                ui.horizontal(|ui| {
                    ui.set_height(height);
                    ui.add_space(*depth as f32 * 12.);
                    if ui
                        .small_button(if open { "−" } else { "+" })
                        .on_hover_text("Browse without scanning music")
                        .clicked()
                    {
                        if open {
                            self.expanded.remove(p);
                        } else {
                            self.expanded.insert(p.clone());
                            self.listings.remove(p);
                        }
                        changed = true;
                    }
                    classic::folder_icon(ui);
                    let name = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy();
                    if ui
                        .add(SelectableLabel::new(current == p, name.as_ref()))
                        .on_hover_text(p.display().to_string())
                        .clicked()
                    {
                        *go = Some(p.clone());
                    }
                    if open {
                        if self.pending.contains_key(p) {
                            ui.small("…");
                        }
                        if let Some(Err(e)) = self.listings.get(p) {
                            ui.label("⚠").on_hover_text(e);
                        }
                    }
                });
            }
        });
        if changed {
            self.rows.clear();
            self.reveal = false;
        }
    }
    pub fn immediate(&self, path: &Path) -> Option<&Listing> {
        self.listings.get(path)
    }
}

pub(super) fn navigation_root(p: &Path) -> bool {
    matches!(
        p.to_str(),
        Some(
            "/" | "/mnt"
                | "/media"
                | "/run"
                | "/run/media"
                | "/home"
                | "/usr"
                | "/var"
                | "/opt"
                | "/etc"
                | "/boot"
                | "/srv"
        )
    ) || ["/sys", "/proc", "/dev"]
        .iter()
        .any(|root| p.starts_with(root))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn root_to_album_and_siblings() {
        let mut tree = Folders::default();
        let album = Path::new("/mnt/Library/Artist/Album");
        tree.locate(album);
        for (parent, names) in [
            ("/", vec!["home", "mnt"]),
            ("/mnt", vec!["Library", "Other"]),
        ] {
            let p = PathBuf::from(parent);
            tree.listings.insert(
                p.clone(),
                Ok(names.into_iter().map(|n| p.join(n)).collect()),
            );
        }
        tree.rebuild(album);
        assert_eq!(tree.rows[0], (0, PathBuf::from("/")));
        assert!(tree.rows.contains(&(4, album.into())));
        assert!(tree.rows.contains(&(2, "/mnt/Other".into())));
        tree.expanded.remove(Path::new("/mnt"));
        tree.rebuild(album);
        assert_eq!(tree.rows.len(), 3);
        assert!(navigation_root(Path::new("/")));
        assert!(!navigation_root(album));
    }
    #[test]
    fn tree_only_lists_direct_real_folders() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        for name in ["Music/Album", "Music 2", ".secret", ".groovetag-backups"] {
            fs::create_dir_all(root.join(name))?;
        }
        std::os::unix::fs::symlink(root, root.join("cycle"))?;
        fs::write(root.join("track.flac"), b"")?;
        assert_eq!(
            children(root, false).unwrap(),
            vec![root.join("Music"), root.join("Music 2")]
        );
        assert_eq!(children(root, true).unwrap().len(), 3);
        Ok(())
    }
    #[test]
    fn up_lists_direct_tracks_and_preserves_scope_on_refresh() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().canonicalize()?;
        let cd = root.join("Album/CD 1");
        fs::create_dir_all(&cd)?;
        let file = root.join("direct.flac");
        assert!(std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "sine=duration=0.04"])
            .arg(&file)
            .status()?
            .success());
        fs::copy(&file, cd.join("nested.flac"))?;
        let mut app = App::default();
        let ctx = eg::Context::default();
        let wait = |app: &mut App| {
            let start = std::time::Instant::now();
            while app.scanning() {
                app.finish_scan(&ctx);
                assert!(start.elapsed().as_secs() < 15);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        app.navigate(&cd);
        wait(&mut app);
        app.up_folder();
        app.up_folder();
        wait(&mut app);
        assert_eq!(app.address, root.display().to_string());
        assert_eq!(app.root, root);
        assert_eq!(app.songs.len(), 1);
        assert_eq!(app.songs[0].path, file);
        app.navigate(&root);
        wait(&mut app);
        assert_eq!(app.songs.len(), 1);
        app.open_folder(&root, false);
        wait(&mut app);
        assert_eq!(app.songs.len(), 2);
        Ok(())
    }
}
