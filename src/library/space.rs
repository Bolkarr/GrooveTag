use super::*;
use std::collections::HashMap;

fn available(p: &Path) -> Result<u64> {
    let s = rustix::fs::statvfs(p)?;
    Ok(s.f_bavail.saturating_mul(s.f_frsize))
}
pub fn preflight(root: &Path, jobs: &[Job], cover: Option<&[u8]>) -> Result<()> {
    check(root, jobs, cover, available)
}
#[derive(Default)]
struct Budget {
    retained: u128,
    stage: u128,
    free: u64,
    path: PathBuf,
}
fn check(
    root: &Path,
    jobs: &[Job],
    cover: Option<&[u8]>,
    free: impl Fn(&Path) -> Result<u64>,
) -> Result<()> {
    let backup = root.join(".groovetag-backups");
    let backup = if backup.try_exists()? {
        backup.as_path()
    } else {
        root
    };
    let mut volumes = HashMap::<u64, Budget>::new();
    for job in jobs {
        let size = job.song.bytes as u128;
        let growth = cover.map_or(0, |b| b.len()) as u128
            + job
                .tags
                .iter()
                .zip(job.song.tags.iter())
                .filter(|(a, b)| a != b)
                .map(|(a, _)| a.len() as u128 * 2)
                .sum::<u128>();
        let parent = job
            .dest
            .ancestors()
            .skip(1)
            .find(|p| p.is_dir())
            .context("Missing destination folder")?;
        for (dir, keep, temp) in [(backup, size + 4096, 0), (parent, growth + 4096, size)] {
            let dev = fs::metadata(dir)?.dev();
            let v = volumes.entry(dev).or_default();
            if v.path.as_os_str().is_empty() {
                v.path = dir.into();
                v.free = free(dir)?;
            }
            v.retained += keep;
            v.stage = v.stage.max(temp);
        }
    }
    for v in volumes.values() {
        let need = v.retained + v.stage + 1024 * 1024;
        ensure!(need<=v.free as u128,"Insufficient space on {} • estimated {} MiB needed for backup and staging, {} MiB available",v.path.display(),need.div_ceil(1048576),v.free>>20);
    }
    Ok(())
}
#[test]
fn low_space_blocks_before_backup() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let p = dir.path().join("song.mp3");
    fs::write(&p, b"unchanged")?;
    let song = Song {
        path: p.clone(),
        version: stamp(&p)?,
        bytes: 1 << 20,
        tags: Fields::default(),
        art: false,
        selected: true,
        bitrate: 0,
        secs: 1,
    };
    let job = Job {
        song,
        target: None,
        dest: p.clone(),
        tags: Fields::default(),
    };
    let jobs = [job];
    assert!(check(dir.path(), &jobs, None, |_| Ok(2 << 20)).is_err());
    check(dir.path(), &jobs, None, |_| Ok(4 << 20))?;
    assert!(check(dir.path(), &jobs, Some(&vec![0; 2 << 20]), |_| Ok(4 << 20)).is_err());
    assert_eq!(fs::read(p)?, b"unchanged");
    assert!(!dir.path().join(".groovetag-backups").exists());
    Ok(())
}
