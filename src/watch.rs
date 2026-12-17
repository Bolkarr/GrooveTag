use super::*;
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

type Snapshot = BTreeMap<PathBuf, [u64; 4]>;

fn changes(root: &Path, mut baseline: Snapshot, stop: &AtomicBool) -> Result<Vec<String>> {
    let mut dirs = vec![root.to_owned()];
    let mut list = vec![];
    while let Some(dir) = dirs.pop() {
        ensure!(
            dir.symlink_metadata()?.is_dir(),
            "Folder disconnected or replaced"
        );
        for entry in dir.read_dir()? {
            ensure!(!stop.load(Ordering::Relaxed), "Stopped");
            let e = entry?;
            let kind = e.file_type()?;
            let path = e.path();
            if kind.is_dir() && !e.file_name().to_string_lossy().starts_with('.') {
                dirs.push(path);
            } else if kind.is_file() && music_path(&path) {
                let Ok(now) = stamp(&path) else { continue };
                let state = match baseline.remove(&path) {
                    None => "New",
                    Some(old) if old != now => "Changed",
                    _ => continue,
                };
                list.push(format!("{state} • {}", path.strip_prefix(root)?.display()));
            }
        }
    }
    for path in baseline.keys() {
        list.push(format!(
            "Missing or unavailable • {}",
            path.strip_prefix(root)?.display()
        ));
    }
    list.sort();
    Ok(list)
}

#[derive(Default)]
pub struct Watch {
    pub enabled: bool,
    due: Option<Instant>,
    pending: Option<Receiver<Result<Vec<String>>>>,
    stop: Arc<AtomicBool>,
    list: Vec<String>,
    status: String,
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
impl Watch {
    pub fn poll(&mut self, ctx: &eg::Context, root: &Path, songs: &[Song]) {
        if !self.enabled {
            return;
        }
        ctx.request_repaint_after(Duration::from_secs(1));
        if let Some(rx) = &self.pending {
            let result = match rx.try_recv() {
                Ok(r) => r,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => Err(anyhow::anyhow!("Watch interrupted")),
            };
            self.list.clear();
            self.status = match result {
                Ok(list) => {
                    self.list = list;
                    format!("{} changes since folder load", self.list.len())
                }
                Err(e) => format!("Cannot check folder • {e}"),
            };
            self.pending = None;
            self.due = Some(Instant::now() + Duration::from_secs(30));
        }
        if self.due.is_some_and(|t| t > Instant::now()) {
            return;
        }
        let root = root.to_owned();
        let baseline = songs.iter().map(|s| (s.path.clone(), s.version)).collect();
        let (tx, rx) = channel();
        self.pending = Some(rx);
        let stop = self.stop.clone();
        std::thread::spawn(move || {
            let _ = tx.send(changes(&root, baseline, &stop));
        });
    }
    pub fn menu(&mut self, ui: &mut Ui) -> bool {
        let mut refresh = false;
        ui.menu_button(
            if self.enabled {
                format!("Watch ({})", self.list.len())
            } else {
                "Watch".into()
            },
            |ui| {
                if ui
                    .checkbox(&mut self.enabled, "Check open folder every 30 seconds")
                    .changed()
                    && !self.enabled
                {
                    *self = Self::default();
                }
                if self.enabled {
                    if self.pending.is_some() {
                        ui.spinner();
                    }
                    ui.label(&self.status);
                    ui.label("Review changes only. Reload resets selection and staged edits.");
                    ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                        for entry in &self.list {
                            ui.label(entry);
                        }
                    });
                    if ui.button("Check now").clicked() {
                        self.due = None;
                    }
                    if ui
                        .button("Reload folder and discard staged edits")
                        .clicked()
                    {
                        refresh = true;
                        ui.close_menu();
                    }
                }
            },
        );
        refresh
    }
}
#[test]
fn review_is_read_only() -> Result<()> {
    let t = tempfile::tempdir()?;
    let root = t.path();
    let path = root.join("old.flac");
    fs::write(&path, b"before")?;
    let old = stamp(&path)?;
    let baseline = BTreeMap::from([(path.clone(), old), (root.join("gone.mp3"), old)]);
    fs::write(&path, b"after")?;
    fs::create_dir(root.join("CD 1"))?;
    fs::write(root.join("CD 1/new.flac"), b"new")?;
    fs::create_dir(root.join(".groovetag-backups"))?;
    fs::write(root.join(".groovetag-backups/hidden.flac"), b"backup")?;
    std::os::unix::fs::symlink(root, root.join("loop"))?;
    let list = changes(root, baseline, &AtomicBool::default())?;
    assert_eq!(
        list,
        [
            "Changed • old.flac",
            "Missing or unavailable • gone.mp3",
            "New • CD 1/new.flac"
        ]
    );
    assert_eq!(fs::read(path)?, b"after");
    Ok(())
}
