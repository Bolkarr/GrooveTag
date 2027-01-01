use super::*;
use std::sync::mpsc::{channel, Receiver};

type Entries = Vec<(bool, PathBuf)>;
pub(super) struct Picker {
    dir: PathBuf,
    address: String,
    pending: Receiver<std::io::Result<Entries>>,
    entries: Entries,
    error: String,
}
fn images(dir: &Path) -> std::io::Result<Entries> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        let folder = path.is_dir();
        if folder
            || path
                .extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| matches!(x.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
        {
            entries.push((folder, path));
        }
    }
    entries.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    Ok(entries)
}
impl Picker {
    pub(super) fn new(path: &Path) -> Self {
        let (tx, pending) = channel();
        let dir = path.to_owned();
        std::thread::spawn(move || {
            let _ = tx.send(images(&dir));
        });
        Self {
            dir: path.into(),
            address: path.display().to_string(),
            pending,
            entries: vec![],
            error: String::new(),
        }
    }
}
impl App {
    pub(super) fn cover_picker(&mut self, ctx: &eg::Context) {
        let Some(mut p) = self.picker.take() else {
            return;
        };
        let mut next = None;
        let mut close = false;
        match p.pending.try_recv() {
            Ok(Ok(v)) => p.entries = v,
            Ok(Err(e)) => p.error = e.to_string(),
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(80))
            }
            _ => {}
        }
        let modal = eg::Modal::new(Id::new("browse-cover")).show(ctx, |ui| {
            ui.set_width(580.);
            ui.heading("Choose file cover art");
            ui.horizontal(|ui| {
                if ui.button("Up").clicked() {
                    next = p.dir.parent().map(Path::to_owned);
                }
                if ui.button("Home").clicked() {
                    next = std::env::var_os("HOME").map(PathBuf::from);
                }
                let a = ui.add(TextEdit::singleline(&mut p.address).desired_width(400.));
                if ui.button("Open").clicked()
                    || a.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                {
                    next = Some(PathBuf::from(&p.address));
                }
            });
            ScrollArea::vertical()
                .id_salt(&p.dir)
                .max_height(360.)
                .auto_shrink([false, false])
                .show_rows(ui, 22., p.entries.len(), |ui, range| {
                    for (dir, path) in &p.entries[range] {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        let label = if *dir {
                            format!("[ {name} ]")
                        } else {
                            name.to_string()
                        };
                        if ui
                            .add_sized([ui.available_width(), 22.], Button::new(label).truncate())
                            .clicked()
                        {
                            next = Some(path.clone());
                        }
                    }
                });
            ui.label(&p.error);
            ui.horizontal(|ui| {
                close = ui.button("Cancel").clicked();
                ui.label("JPEG or PNG up to 12 MB");
            });
        });
        if close || modal.should_close() {
            return;
        }
        if let Some(path) = next {
            if path.is_dir() {
                p = Picker::new(&path);
            } else {
                match self.queue_art(ctx, &path) {
                    Ok(()) => return,
                    Err(e) => p.error = e.to_string(),
                }
            }
        }
        self.picker = Some(p);
    }
}
