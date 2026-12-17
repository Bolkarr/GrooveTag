// A crash marker is advisory, never authority to restore a path automatically.
use super::*;
use std::{io::Write, os::unix::fs::MetadataExt, sync::Mutex};

pub struct Pending {
    path: PathBuf,
    file: Mutex<fs::File>,
}

impl Pending {
    pub fn begin(journal: &Path) -> Result<Self> {
        let path = journal.with_extension("pending");
        let file = fs::File::create_new(&path)?;
        file.sync_all()?;
        sync_parent(&path)?;
        Ok(Self {
            path,
            file: Mutex::new(file),
        })
    }
    pub fn record(&self, source: &Path, backup: &Path) -> Result<()> {
        sync_parent(backup)?;
        let mut f = self
            .file
            .lock()
            .map_err(|_| anyhow::anyhow!("Recovery log unavailable"))?;
        serde_json::to_writer(&mut *f, &(source, backup))?;
        writeln!(f)?;
        f.sync_all()?;
        Ok(())
    }
    pub fn finish(self) -> Result<()> {
        let current = self.path.symlink_metadata()?;
        let saved = self
            .file
            .lock()
            .map_err(|_| anyhow::anyhow!("Recovery log unavailable"))?
            .metadata()?;
        ensure!(
            current.is_file() && current.dev() == saved.dev() && current.ino() == saved.ino(),
            "Recovery marker changed"
        );
        fs::remove_file(&self.path)?;
        sync_parent(&self.path)
    }
}
fn sync_parent(path: &Path) -> Result<()> {
    fs::File::open(path.parent().context("Missing parent")?)?
        .sync_all()
        .context("Storage must support directory sync for safe recovery")
}

pub fn pending(root: &Path) -> bool {
    let dir = root.join(".groovetag-backups");
    dir.symlink_metadata().is_ok_and(|m| m.is_dir())
        && dir.read_dir().is_ok_and(|mut it| {
            it.any(|r| {
                r.is_ok_and(|e| {
                    e.path().extension().is_some_and(|x| x == "pending")
                        && e.file_type().is_ok_and(|m| m.is_file())
                })
            })
        })
}
pub fn report(journal: &Path) -> Result<String> {
    let marker = journal.with_extension("pending");
    let m = marker.symlink_metadata()?;
    ensure!(
        m.is_file() && m.len() <= 16 * 1024 * 1024,
        "Invalid or oversized recovery log"
    );
    let mut result = String::from(
        "Verified backups recorded before installation. Check current files before restoring.\n",
    );
    for line in fs::read_to_string(marker)?.lines() {
        let (source, backup): (PathBuf, PathBuf) = serde_json::from_str(line)?;
        result.push_str(&format!("{} → {}\n", source.display(), backup.display()));
    }
    Ok(result)
}
