use super::*;
use serde::{Deserialize, Serialize};
use std::io::Read;
#[derive(Default, Clone, Copy, Serialize, Deserialize)]
pub(super) struct Extras {
    pub gain: bool,
    pub limit: u32,
    pub lrc: bool,
}
#[derive(Serialize, Deserialize)]
struct Saved {
    base: PathBuf,
    preset: String,
    jobs: Vec<(PathBuf, PathBuf, [u64; 4])>,
    write_list: bool,
    extras: Extras,
}
pub(super) fn path() -> PathBuf {
    browser::Prefs::path().with_file_name("exports-v1.json")
}
pub(super) fn save(path: &Path, plans: &[ExportPlan]) -> Result<()> {
    let entries = plans
        .iter()
        .map(|p| {
            Ok(Saved {
                base: p.base.clone(),
                preset: p.preset.0.into(),
                write_list: p.write_list,
                extras: p.extras,
                jobs: p
                    .jobs
                    .iter()
                    .map(|(s, d)| Ok((s.clone(), d.clone(), stamp(s)?)))
                    .collect::<Result<_>>()?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let dir = path.parent().context("Missing configuration directory")?;
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut tmp, &entries)?;
    ensure!(
        tmp.as_file().metadata()?.len() <= 32 * 1024 * 1024,
        "Queue exceeds 32 MiB"
    );
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    fs::File::open(dir)?.sync_all()?;
    Ok(())
}
pub(super) fn restore(path: &Path) -> Result<Vec<ExportPlan>> {
    let meta = path.symlink_metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= 32 * 1024 * 1024,
        "Invalid saved queue"
    );
    let entries: Vec<Saved> = serde_json::from_slice(&fs::read(path)?)?;
    let mut plans = vec![];
    let mut targets = std::collections::HashSet::new();
    for p in entries {
        let preset = PRESETS
            .iter()
            .find(|v| v.0 == p.preset)
            .context("Unknown saved format")?;
        ensure!(
            p.base.is_absolute() && !p.jobs.is_empty(),
            "Invalid saved destination"
        );
        let mut jobs = vec![];
        for (src, dest, version) in p.jobs {
            ensure!(
                src.is_absolute() && stamp(&src)? == version,
                "Source changed • rebuild queue for {}",
                src.display()
            );
            ensure!(
                dest.strip_prefix(&p.base)?
                    .components()
                    .all(|v| matches!(v, std::path::Component::Normal(_)))
                    && dest.extension().is_some_and(|e| e == preset.1)
                    && src != dest
                    && targets.insert(dest.clone()),
                "Unsafe or duplicate saved destination"
            );
            jobs.push((src, dest));
        }
        plans.push(ExportPlan {
            jobs,
            base: p.base,
            preset,
            reuse: true,
            write_list: p.write_list,
            extras: p.extras,
        });
    }
    Ok(plans)
}
pub(super) fn sidecar(src: &Path, dest: &Path) -> Result<()> {
    let from = src.with_extension("lrc");
    let to = dest.with_extension("lrc");
    if from == to || !from.try_exists()? {
        return Ok(());
    }
    let m = from.symlink_metadata()?;
    ensure!(m.is_file() && m.len() <= 4 * 1024 * 1024, "Invalid LRC");
    let bytes = fs::read(&from)?;
    if !to.try_exists()? {
        archive::export(&to, &bytes)?;
    }
    ensure!(
        to.symlink_metadata()?.is_file()
            && to.metadata()?.len() == bytes.len() as u64
            && fs::read(&to)? == bytes
            && fs::read(&from)? == bytes,
        "Different or changed LRC • {}",
        to.display()
    );
    Ok(())
}
pub(super) fn tune(src: &Path) -> Result<(usize, String)> {
    let now = std::time::Instant::now();
    let mut f = fs::File::open(src)?.take(16 * 1024 * 1024);
    let mut sink = std::io::sink();
    let n = std::io::copy(&mut f, &mut sink)?;
    let speed = n as f64 / 1048576. / now.elapsed().as_secs_f64().max(0.000001);
    let workers = cpu_count().min(if speed < 30. {
        1
    } else if speed < 100. {
        2
    } else {
        4
    });
    Ok((workers,format!("Sample read {speed:.1} MiB/s • {workers} workers suggested • OS cache may affect results")))
}
pub(super) fn adapt(src: &Path, out: &Path, options: Extras, write: bool) -> Result<()> {
    if !options.gain && options.limit == 0 {
        return Ok(());
    }
    let song = read(out)?;
    let mut tags = song.tags.clone();
    if options.gain {
        let [gain, peak] = gain::measure(std::slice::from_ref(&song))?;
        tags[73] = gain;
        tags[74] = peak;
    }
    let cover = if options.limit > 0 && probe(src)?.art {
        Some(web::resize(&artwork(src)?, options.limit)?)
    } else {
        None
    };
    if write {
        if tags != song.tags || cover.is_some() {
            let job = Job {
                song,
                tags: tags.clone(),
                dest: out.into(),
                target: None,
            };
            apply_progress(
                out.parent().unwrap(),
                &job,
                cover.as_deref(),
                false,
                None,
                |_| {},
            )?;
        }
    }
    if options.gain {
        ensure!(
            read(out)?.tags[73..75] == tags[73..75],
            "ReplayGain mismatch"
        );
    }
    if let Some(bytes) = cover {
        ensure!(artwork(out)? == bytes, "Portable cover mismatch");
    }
    Ok(())
}

#[test]
fn restore_portable_export() -> Result<()> {
    let t = tempfile::tempdir()?;
    let dir = t.path();
    let src = tests::fixture(dir)?;
    let base = dir.join("portable");
    let dest = base.join("track.mp3");
    let path = dir.join("queue.json");
    let options = Extras {
        gain: true,
        limit: 16,
        lrc: true,
    };
    let plan = ExportPlan {
        jobs: vec![(src.clone(), dest.clone())],
        base,
        preset: &PRESETS[0],
        reuse: false,
        write_list: true,
        extras: options,
    };
    fs::write(src.with_extension("lrc"), "lyrics")?;
    save(&path, &[plan])?;
    let original = digest(&src)?;
    for _ in 0..2 {
        let q = restore(&path)?;
        let (tx, rx) = channel();
        run_queue(q, 1, Arc::default(), Arc::default(), tx);
        let log = rx.iter().collect::<Vec<_>>().join(" ");
        assert!(log.contains("Verified •"), "{log}");
    }
    assert_eq!(digest(&src)?, original);
    assert_eq!(decode_cover(&artwork(&dest)?)?.width(), 16);
    assert!(!read(&dest)?.tags[73].is_empty());
    assert_eq!(fs::read(dest.with_extension("lrc"))?, b"lyrics");
    fs::write(dest.with_extension("lrc"), "different")?;
    assert!(sidecar(&src, &dest).is_err());
    fs::write(&dest, "broken")?;
    assert!(render_with(
        &src,
        &dest,
        &PRESETS[0],
        &AtomicBool::default(),
        true,
        options
    )
    .is_err());
    fs::write(&src, "changed")?;
    assert!(restore(&path).is_err());
    Ok(())
}

#[test]
fn paused_queue_can_cancel_without_output() -> Result<()> {
    let t = tempfile::tempdir()?;
    let base = t.path().to_path_buf();
    let src = tests::fixture(&base)?;
    let dest = base.join("out.mp3");
    let q = vec![ExportPlan {
        base,
        jobs: vec![(src, dest.clone())],
        preset: &PRESETS[0],
        reuse: false,
        write_list: false,
        extras: Extras::default(),
    }];
    let pause = Arc::new(AtomicBool::new(true));
    let stop = Arc::new(AtomicBool::new(false));
    let cancel = stop.clone();
    let (tx, rx) = channel();
    let handle = std::thread::spawn(move || run_queue(q, 1, stop, pause, tx));
    rx.recv_timeout(std::time::Duration::from_secs(4))?;
    let waiting = rx.recv_timeout(std::time::Duration::from_millis(200));
    cancel.store(true, Ordering::Release);
    handle.join().unwrap();
    assert!(waiting.is_err());
    assert!(!dest.exists());
    Ok(())
}
