use super::*;
use std::collections::HashMap;

fn available(p: &Path) -> Result<u64> {
    let s = rustix::fs::statvfs(p)?;
    Ok(s.f_bavail.saturating_mul(s.f_frsize))
}
pub fn preflight(root: &Path, jobs: &[Job], cover: Option<&[u8]>) -> Result<()> {
    preflight_workers(root, jobs, cover, 1)
}
pub fn preflight_workers(
    root: &Path,
    jobs: &[Job],
    cover: Option<&[u8]>,
    workers: usize,
) -> Result<()> {
    check(root, jobs, cover, workers, available)
}
#[derive(Default)]
struct Budget {
    retained: u128,
    stages: Vec<u128>,
    free: u64,
    path: PathBuf,
}
fn check(
    root: &Path,
    jobs: &[Job],
    cover: Option<&[u8]>,
    workers: usize,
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
            // Each in-place writer may need both a stage and a rollback copy.
            if temp > 0 {
                let peak = if job.dest == job.song.path {
                    temp * 2
                } else {
                    temp
                };
                v.stages.push(peak);
                v.stages.sort_unstable_by(|a, b| b.cmp(a));
                v.stages.truncate(workers.max(1));
            }
        }
    }
    for v in volumes.values() {
        let need = v.retained + v.stages.iter().sum::<u128>() + 1024 * 1024;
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
        search: None,
        cached: false,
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
    assert!(check(dir.path(), &jobs, None, 1, |_| Ok(2 << 20)).is_err());
    check(dir.path(), &jobs, None, 1, |_| Ok(5 << 20))?;
    assert!(check(dir.path(), &jobs, Some(&vec![0; 2 << 20]), 1, |_| Ok(
        5 << 20
    ))
    .is_err());
    let mut second = jobs[0].song.clone();
    second.path = dir.path().join("second.mp3");
    let jobs = [
        jobs.into_iter().next().unwrap(),
        Job {
            dest: second.path.clone(),
            song: second,
            tags: Fields::default(),
            target: None,
        },
    ];
    check(dir.path(), &jobs, None, 1, |_| Ok(6 << 20))?;
    assert!(check(dir.path(), &jobs, None, 2, |_| Ok(6 << 20)).is_err());
    assert_eq!(fs::read(p)?, b"unchanged");
    assert!(!dir.path().join(".groovetag-backups").exists());
    Ok(())
}
