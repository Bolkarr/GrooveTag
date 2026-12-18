mod gpu;
mod spectrum;
use super::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    os::unix::fs::MetadataExt,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{SystemTime, UNIX_EPOCH},
};

type Files = BTreeMap<PathBuf, Entry>;
#[derive(Serialize, Deserialize, Clone)]
struct Entry {
    #[serde(skip)]
    chart: Vec<[u8; 32]>,
    sha256: String,
    pcm: String,
    rate: u64,
    channels: u64,
    samples: u64,
    codec: String,
    bytes: u64,
    art: bool,
    #[serde(skip)]
    fingerprint: Vec<u32>,
}
impl Entry {
    fn audio(&self) -> (&str, u64, u64) {
        (&self.pcm, self.rate, self.channels)
    }
    fn summary(&self) -> String {
        format!(
            "{} • {} Hz • {} ch • {:.1}s • {:.2} MiB{}",
            self.codec,
            self.rate,
            self.channels,
            self.samples as f64 / self.rate as f64,
            self.bytes as f64 / 1048576.,
            if self.art { " • art" } else { "" }
        )
    }
}
#[derive(Serialize, Deserialize)]
struct Snapshot {
    schema: u8,
    root: PathBuf,
    created: u64,
    files: Files,
}
#[derive(Serialize, Deserialize)]
struct Document {
    checksum: String,
    snapshot: Snapshot,
}
fn checksum(s: &Snapshot) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(s)?)))
}
fn load(path: &Path, root: &Path) -> Result<Snapshot> {
    ensure!(
        path.symlink_metadata()?.is_file(),
        "Baseline must be a regular file"
    );
    let d: Document = serde_json::from_reader(std::io::BufReader::new(fs::File::open(path)?))?;
    ensure!(
        d.snapshot.schema == 1 && checksum(&d.snapshot)? == d.checksum,
        "Baseline is damaged or incompatible"
    );
    ensure!(
        d.snapshot.root == root,
        "Baseline belongs to {}",
        d.snapshot.root.display()
    );
    Ok(d.snapshot)
}
fn save(path: &Path, result: &Report) -> Result<()> {
    ensure!(
        result.errors == 0 && !result.snapshot.files.is_empty(),
        "Cannot save incomplete baseline"
    );
    ensure!(
        path.extension().is_some_and(|x| x == "json"),
        "Use a new .json filename"
    );
    #[derive(Serialize)]
    struct Out<'a> {
        checksum: String,
        snapshot: &'a Snapshot,
    }
    let snapshot = &result.snapshot;
    let doc = Out {
        checksum: checksum(snapshot)?,
        snapshot,
    };
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().context("Choose a folder")?)?;
    {
        let mut writer = std::io::BufWriter::new(&mut temp);
        serde_json::to_writer(&mut writer, &doc)?;
        std::io::Write::flush(&mut writer)?;
    }
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path)?;
    fs::File::open(path.parent().unwrap())?.sync_all()?;
    Ok(())
}
pub(crate) fn identify(path: &Path) -> Result<Vec<u32>> {
    let r = convert::ffmpeg(path)
        .args([
            "-t",
            "90",
            "-ac",
            "1",
            "-ar",
            "11025",
            "-f",
            "chromaprint",
            "-fp_format",
            "raw",
            "pipe:1",
        ])
        .output()?;
    ensure!(
        r.status.success() && r.stderr.is_empty(),
        "Chromaprint unavailable"
    );
    Ok(r.stdout
        .chunks_exact(4)
        .map(|v| u32::from_ne_bytes(v.try_into().unwrap()))
        .collect())
}
fn inspect(
    path: &Path,
    similar: bool,
    spectral: &Option<gpu::Engine>,
) -> Result<(Entry, Option<String>)> {
    let stamp = || -> Result<_> {
        let m = path.symlink_metadata()?;
        ensure!(m.is_file(), "Expected regular file");
        Ok((m.dev(), m.ino(), m.len(), m.ctime(), m.ctime_nsec()))
    };
    let before = stamp()?;
    let stream = convert::probe(path)?;
    ensure!(
        stream.channels > 0 && stream.rate > 0,
        "Invalid audio properties"
    );
    let hash = library::integrity::digest(path)?;
    let mut signal = spectrum::Spectrum::new(stream.rate, stream.channels);
    signal.engine = spectral.clone().unwrap_or_default();
    let (bytes, pcm) = convert::pcm_observed(path, |chunk| {
        if spectral.is_some() {
            signal.observe(chunk)
        }
    })?;
    ensure!(bytes % (4 * stream.channels) == 0, "Incomplete sample");
    let samples = bytes / (4 * stream.channels);
    ensure!(
        stream.declared_samples.is_none_or(|n| samples == n),
        "FLAC sample count mismatch"
    );
    let fingerprint = if similar {
        identify(path).unwrap_or_default()
    } else {
        vec![]
    };
    ensure!(stamp()? == before, "Changed while scanning");
    let hex = |d: &[u8]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let advice = signal.warning();
    Ok((
        Entry {
            chart: signal.chart,
            sha256: hex(&hash),
            pcm: hex(&pcm),
            samples,
            rate: stream.rate,
            channels: stream.channels,
            codec: stream.codec,
            art: stream.art,
            bytes: before.2,
            fingerprint,
        },
        advice,
    ))
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Spectrum,
    New,
    Scanned,
    Unchanged,
    Metadata,
    Audio,
    Moved,
    Missing,
    Unreadable,
    Copy,
    Samples,
    Similar,
}
impl Kind {
    fn title(self) -> &'static str {
        match self {
            Self::Spectrum => "Spectral advisory",
            Self::Scanned => "Scanned",
            Self::New => "New",
            Self::Unchanged => "Unchanged",
            Self::Metadata => "Same audio • file changed",
            Self::Audio => "Audio changed",
            Self::Moved => "Possible move",
            Self::Missing => "Missing",
            Self::Unreadable => "Unreadable",
            Self::Copy => "Exact copy",
            Self::Samples => "Identical PCM",
            Self::Similar => "Possible match",
        }
    }
    fn duplicate(self) -> bool {
        matches!(self, Self::Copy | Self::Samples | Self::Similar)
    }
}
struct Row {
    kind: Kind,
    path: PathBuf,
    detail: String,
    other: Option<PathBuf>,
}
struct Report {
    snapshot: Snapshot,
    rows: Vec<Row>,
    errors: usize,
    similar_skipped: usize,
    compared: bool,
}
pub(crate) fn related(a: &[u32], b: &[u32]) -> bool {
    (0..=4).any(|offset| {
        aligned(&a[offset.min(a.len())..], b)
            || (offset > 0 && aligned(a, &b[offset.min(b.len())..]))
    })
}
fn automatic_workers(path: &Path) -> usize {
    let ram = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let mb = ram
        .lines()
        .find(|l| l.starts_with("MemAvailable:"))
        .and_then(|l| l.split_whitespace().nth(1)?.parse::<usize>().ok())
        .unwrap_or(1024 * 1024)
        / 1024;
    let fast = path.metadata().ok().is_some_and(|m| {
        let d = m.dev();
        let key = format!(
            "/sys/dev/block/{}:{}",
            rustix::fs::major(d),
            rustix::fs::minor(d)
        );
        ["/queue/rotational", "/../queue/rotational"]
            .iter()
            .any(|suffix| {
                std::fs::read_to_string(format!("{key}{suffix}")).is_ok_and(|s| s.trim() == "0")
            })
    });
    convert::cpu_count()
        .min(if fast { 4 } else { 2 })
        .min(mb / 512)
        .max(1)
}
fn backend() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") {
        return "AVX2";
    }
    "portable"
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn distance(a: &[u32], b: &[u32]) -> usize {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x ^ y).count_ones() as usize)
        .sum()
}
fn aligned(a: &[u32], b: &[u32]) -> bool {
    let n = a.len().min(b.len());
    if n < 64 {
        return false;
    }
    // Compare time-aligned fingerprints only. Reject flat signals such as silence.
    let varied = |v: &[u32]| v[..n].windows(2).filter(|p| p[0] != p[1]).take(24).count() >= 24;
    if !varied(a) || !varied(b) {
        return false;
    }
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") {
        // SAFETY: checked CPU support immediately above.
        return unsafe { distance(a, b) } <= n * 3;
    }
    let mut difference = 0;
    for (x, y) in a.iter().zip(b) {
        difference += (x ^ y).count_ones() as usize;
        if difference > n * 3 {
            return false;
        }
    }
    true
}
// Longer offsets require at least 128 overlapping varied fingerprint frames.
fn recording_shift(a: &[u32], b: &[u32]) -> Option<i32> {
    for offset in 0..=24usize {
        for (x, y, sign) in [(a, b, 1), (b, a, -1)] {
            if offset == 0 && sign < 0 {
                continue;
            }
            let Some(rest) = x.get(offset..) else {
                continue;
            };
            if offset > 4 && rest.len().min(y.len()) < 128 {
                continue;
            }
            if aligned(rest, y) {
                return Some(sign * offset as i32);
            }
        }
    }
    None
}
fn comparison(a: &Entry, b: &Entry) -> String {
    if a.sha256 == b.sha256 {
        return "Identical file hashes • either copy".into();
    }
    if a.audio() == b.audio() {
        return "Same decoded audio • compare tags and cover art".into();
    }
    let lossless = |e: &Entry| {
        matches!(e.codec.as_str(), "flac" | "alac" | "wavpack" | "ape")
            || e.codec.starts_with("pcm_")
    };
    let hint = match (lossless(a), lossless(b)) {
        (true, false) => "A has a potentially lossless codec",
        (false, true) => "B has a potentially lossless codec",
        _ => "Compare both recordings by ear",
    };
    format!("{hint} • different audio, verify the edition before choosing")
}
fn duplicates(files: &Files, rows: &mut Vec<Row>, stop: &AtomicBool) -> Result<()> {
    let mut exact = HashMap::new();
    let mut samples = HashMap::new();
    let mut buckets: HashMap<u64, Vec<(&PathBuf, &Entry)>> = HashMap::new();
    for (path, e) in files {
        ensure!(!stop.load(Ordering::Relaxed), "Cancelled");
        let mut add = |kind, other: &PathBuf, info: &Entry| {
            rows.push(Row {
                kind,
                path: path.clone(),
                other: Some(other.clone()),
                detail: format!("{} ↔ {} • {}", e.summary(), other.display(), info.summary()),
            })
        };
        if let Some((p, x)) = exact.get(&e.sha256) {
            add(Kind::Copy, *p, *x);
            continue;
        }
        exact.insert(&e.sha256, (path, e));
        if let Some((p, x)) = samples.get(&e.audio()) {
            add(Kind::Samples, *p, *x);
            continue;
        }
        samples.insert(e.audio(), (path, e));
        if e.fingerprint.len() >= 64 {
            let time = e.samples / e.rate;
            if let Some((p, x, shift)) = (time.saturating_sub(3)..=time + 3)
                .filter_map(|k| buckets.get(&k))
                .flatten()
                .find_map(|&(p, x)| {
                    recording_shift(&e.fingerprint, &x.fingerprint).map(|s| (p, x, s))
                })
            {
                add(Kind::Similar, p, x);
                rows.last_mut()
                    .unwrap()
                    .detail
                    .push_str(&format!(" • A offset {shift:+} fingerprint frames vs B"));
            }
            buckets.entry(time).or_default().push((path, e));
        }
    }
    Ok(())
}
fn compare(files: &Files, old: &Files, bad: &HashSet<PathBuf>, rows: &mut Vec<Row>) {
    let mut missing: HashMap<&str, Vec<&PathBuf>> = HashMap::new();
    let mut arrivals: HashMap<&str, usize> = HashMap::new();
    for (p, e) in old {
        if !files.contains_key(p) && !bad.contains(p) {
            missing.entry(&e.sha256).or_default().push(p);
        }
    }
    for (p, e) in files {
        if !old.contains_key(p) {
            *arrivals.entry(&e.sha256).or_default() += 1;
        }
    }
    for (p, e) in files {
        let mut detail = e.summary();
        let kind = match old.get(p) {
            Some(x) if x.sha256 == e.sha256 => Kind::Unchanged,
            Some(x) if x.audio() == e.audio() => Kind::Metadata,
            Some(x) => {
                detail = format!("{} → {}", x.summary(), detail);
                Kind::Audio
            }
            None if arrivals[e.sha256.as_str()] == 1
                && missing.get(e.sha256.as_str()).is_some_and(|v| v.len() == 1) =>
            {
                let prev = missing.remove(e.sha256.as_str()).unwrap()[0];
                detail = format!("Previously {}", prev.display());
                Kind::Moved
            }
            None => Kind::New,
        };
        rows.push(Row {
            kind,
            path: p.clone(),
            other: None,
            detail,
        });
    }
    for p in missing.into_values().flatten() {
        rows.push(Row {
            kind: Kind::Missing,
            path: p.clone(),
            other: None,
            detail: old[p].summary(),
        });
    }
}
enum Event {
    Progress(String),
    Finish(Result<Report>),
}
fn run(
    root: &Path,
    baseline: Option<&Path>,
    similar: bool,
    stop: &AtomicBool,
    notify: impl Fn(String),
) -> Result<Report> {
    run_options(root, baseline, similar, None, 1, stop, notify)
}
fn run_options(
    root: &Path,
    baseline: Option<&Path>,
    similar: bool,
    spectral: Option<gpu::Engine>,
    workers: usize,
    stop: &AtomicBool,
    notify: impl Fn(String),
) -> Result<Report> {
    ensure!(
        root.is_absolute() && root.is_dir(),
        "Open a library folder first"
    );
    let old = baseline.map(|p| load(p, root)).transpose()?;
    let mut pending = vec![root.to_owned()];
    let mut paths = vec![];
    while let Some(dir) = pending.pop() {
        for item in dir
            .read_dir()
            .with_context(|| format!("Cannot list {}", dir.display()))?
        {
            ensure!(!stop.load(Ordering::Relaxed), "Cancelled");
            let item = item?;
            let ty = item.file_type()?;
            let p = item.path();
            if ty.is_dir() && !item.file_name().to_string_lossy().starts_with('.') {
                pending.push(p);
            } else if ty.is_file() && music_path(&p) {
                ensure!(p.to_str().is_some(), "Non-UTF8 path • {}", p.display());
                paths.push(p);
            }
        }
    }
    paths.sort();
    let mut files = Files::new();
    let mut rows = vec![];
    let mut bad = HashSet::new();
    let mut similar_skipped = 0;
    let spectral = &spectral;
    let workers = workers.clamp(1, convert::cpu_count().min(4));
    for (batch, chunk) in paths.chunks(workers).enumerate() {
        ensure!(!stop.load(Ordering::Relaxed), "Cancelled");
        notify(format!(
            "{} / {} • {}",
            batch * workers + 1,
            paths.len(),
            chunk[0].strip_prefix(root)?.display()
        ));
        let results = if workers == 1 {
            vec![inspect(&chunk[0], similar, spectral)]
        } else {
            std::thread::scope(|scope| {
                let jobs = chunk
                    .iter()
                    .map(|p| scope.spawn(move || inspect(p, similar, spectral)))
                    .collect::<Vec<_>>();
                jobs.into_iter()
                    .map(|j| {
                        j.join()
                            .unwrap_or_else(|_| Err(anyhow::anyhow!("Scan worker interrupted")))
                    })
                    .collect()
            })
        };
        for (p, result) in chunk.iter().zip(results) {
            let path = p.strip_prefix(root)?.to_owned();
            match result {
                Ok((e, advice)) => {
                    if let Some(detail) = advice {
                        rows.push(Row {
                            kind: Kind::Spectrum,
                            path: path.clone(),
                            other: None,
                            detail,
                        });
                    }
                    if similar && e.fingerprint.len() < 64 {
                        similar_skipped += 1;
                    }
                    files.insert(path, e);
                }
                Err(e) => {
                    bad.insert(path.clone());
                    rows.push(Row {
                        kind: Kind::Unreadable,
                        path,
                        other: None,
                        detail: format!("{e:#}"),
                    });
                }
            }
        }
        ensure!(!stop.load(Ordering::Relaxed), "Cancelled");
    }
    notify("Comparing audio and files…".into());
    if let Some(o) = &old {
        compare(&files, &o.files, &bad, &mut rows);
    } else {
        for (path, entry) in &files {
            rows.push(Row {
                path: path.clone(),
                kind: Kind::Scanned,
                other: None,
                detail: entry.summary(),
            });
        }
    }
    duplicates(&files, &mut rows, stop)?;
    rows.sort_by_key(|r| r.kind == Kind::Unchanged);
    for e in files.values_mut() {
        e.fingerprint = vec![];
    }
    Ok(Report {
        snapshot: Snapshot {
            schema: 1,
            root: root.into(),
            created: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
            files,
        },
        rows,
        errors: bad.len(),
        similar_skipped,
        compared: old.is_some(),
    })
}

#[derive(Default)]
pub struct Panel {
    spectral: bool,
    cpu_only: bool,
    engine: gpu::Engine,
    workers: usize,
    pub open: bool,
    root: PathBuf,
    filename: String,
    similar: bool,
    report: Option<Report>,
    notice: String,
    filter: usize,
    search: String,
    pair: Option<(PathBuf, PathBuf)>,
    pending: Option<Receiver<Event>>,
    stop: Arc<AtomicBool>,
}
impl Panel {
    pub fn show(&mut self, root: &Path) {
        self.report = None;
        self.notice.clear();
        if self.root != root || self.filename.is_empty() {
            *self = Self {
                root: root.into(),
                filename: ".groovetag-baseline.json".into(),
                ..Default::default()
            };
        }
        self.open = true;
        if self.workers == 0 {
            self.workers = automatic_workers(root);
        }
    }
    fn start(&mut self, compare: bool) {
        let root = self.root.clone();
        let base = compare.then(|| root.join(&self.filename));
        let similar = self.similar;
        self.engine = gpu::Engine::new(self.spectral && !self.cpu_only);
        let spectral = self.spectral.then(|| self.engine.clone());
        let workers = self.workers;
        self.pair = None;
        self.report = None;
        self.search.clear();
        self.filter = 0;
        self.notice = "Finding files…".into();
        let (tx, rx) = channel();
        self.pending = Some(rx);
        self.stop = Arc::default();
        let stop = self.stop.clone();
        std::thread::spawn(move || {
            let r = run_options(
                &root,
                base.as_deref(),
                similar,
                spectral,
                workers,
                &stop,
                |line| {
                    let _ = tx.send(Event::Progress(line));
                },
            );
            let _ = tx.send(Event::Finish(r));
        });
    }
    fn poll(&mut self, ctx: &eg::Context) {
        let Some(rx) = &self.pending else { return };
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
        loop {
            match rx.try_recv() {
                Ok(Event::Progress(line)) => self.notice = line,
                Ok(Event::Finish(r)) => {
                    self.pending = None;
                    if self.stop.load(Ordering::Relaxed) {
                        self.notice = "Cancelled • no files changed".into();
                        return;
                    }
                    match r {
                        Err(e) => self.notice = format!("{e:#}"),
                        Ok(report) => {
                            self.notice = if report.compared {
                                "Comparison finished • baseline unchanged"
                            } else {
                                "Scan finished • review before saving a baseline"
                            }
                            .into();
                            self.report = Some(report);
                        }
                    }
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    self.notice = "Scan stopped • no baseline saved".into();
                    self.pending = None;
                    break;
                }
            }
        }
    }
}
fn csv_report(r: &Report) -> Result<Vec<u8>> {
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record(["Result", "Path", "Details", "File SHA-256", "PCM SHA-256"])?;
    let safe = |text: &str| {
        if text.starts_with(['=', '+', '-', '@', '\t', '\r', '\n']) {
            format!("'{text}")
        } else {
            text.to_owned()
        }
    };
    let record = |w: &mut csv::Writer<Vec<u8>>, name: &str, p: &Path, d: &str| -> Result<()> {
        let entry = r.snapshot.files.get(p);
        w.write_record([
            name,
            &safe(p.to_str().context("Invalid path")?),
            &safe(d),
            entry.map_or("", |e| e.sha256.as_str()),
            entry.map_or("", |e| e.pcm.as_str()),
        ])?;
        Ok(())
    };
    for row in &r.rows {
        record(&mut w, row.kind.title(), &row.path, &row.detail)?;
    }
    Ok(w.into_inner()?)
}
fn export_report(r: &Report) -> Result<PathBuf> {
    let p = r.snapshot.root.join(format!(
        "GrooveTag-integrity-{}.csv",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis()
    ));
    archive::export(&p, &csv_report(r)?)?;
    Ok(p)
}
fn exit_code(r: &Report) -> i32 {
    if r.errors > 0 {
        2
    } else if r.rows.iter().any(|row| {
        matches!(
            row.kind,
            Kind::Missing | Kind::New | Kind::Audio | Kind::Metadata | Kind::Moved
        )
    }) {
        1
    } else {
        0
    }
}
pub fn cli() -> Result<i32> {
    let args = std::env::args_os().skip(2).collect::<Vec<_>>();
    ensure!(
        (1..=2).contains(&args.len()),
        "Usage: groovetag --verify-archive FOLDER [BASELINE.json]"
    );
    let root = Path::new(&args[0]).canonicalize()?;
    let baseline = root.join(
        args.get(1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(".groovetag-baseline.json")),
    );
    let r = run(
        &root,
        Some(&baseline),
        false,
        &AtomicBool::new(false),
        |_| {},
    )?;
    std::io::Write::write_all(&mut std::io::stdout().lock(), &csv_report(&r)?)?;
    Ok(exit_code(&r))
}
impl App {
    pub fn protection_dialog(&mut self, ctx: &eg::Context) {
        let panel = &mut self.protection;
        if !panel.open {
            return;
        }
        panel.poll(ctx);
        let busy = panel.pending.is_some();
        let width = (ctx.screen_rect().width() - 90.).min(1040.);
        dialog(ctx, "protect", "Archive protection".into(), |ui| {
            ui.set_width(width);
            ui.label(format!("{} • All supported files in this folder and subfolders, including unchecked tracks",panel.root.display()));
            ui.label("Read-only scan • Hidden folders and symbolic links are skipped. Nothing is deleted.");
            ui.add_enabled_ui(!busy, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Baseline");
                    ui.add_sized(
                        [width - 105., 22.],
                        TextEdit::singleline(&mut panel.filename),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "{} CPUs • {} • Workers",
                        convert::cpu_count(),
                        backend()
                    ));
                    if ui.button("Auto").clicked() {
                        panel.workers = automatic_workers(&panel.root);
                    }
                    ui.add(
                        DragValue::new(&mut panel.workers).range(1..=convert::cpu_count().min(4)),
                    );
                    ui.checkbox(&mut panel.spectral, "Spectra • hover a result path")
                        .on_hover_text(
                            "Sample high-frequency energy in the first channel. Advisory only.",
                        );
                    ui.checkbox(&mut panel.cpu_only, "CPU only");
                    if ui.button("Scan archive").clicked() {
                        panel.start(false);
                    }
                    if ui.button("Compare with baseline").clicked() {
                        panel.start(true);
                    }
                    ui.checkbox(
                        &mut panel.similar,
                        "Find possible cross-format matches locally (Chromaprint)",
                    );
                });
            });
            let status = panel.engine.status();
            if !status.is_empty() {
                ui.label(
                    RichText::new(&status).color(if status.starts_with("CPU fallback") {
                        ui.visuals().warn_fg_color
                    } else {
                        ui.visuals().text_color()
                    }),
                );
            }
            if panel.pending.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    if ui.button("Cancel after current file").clicked() {
                        panel.stop.store(true, Ordering::Relaxed);
                    }
                });
            }
            ui.add_sized([width, 22.], Label::new(&panel.notice).truncate())
                .on_hover_text(&panel.notice);
            if let Some(r) = &panel.report {
                let duplicates = r.rows.iter().filter(|row| row.kind.duplicate()).count();
                let changes = r
                    .rows
                    .iter()
                    .filter(|row| {
                        !row.kind.duplicate()
                            && !matches!(row.kind, Kind::Unchanged | Kind::Scanned | Kind::Spectrum)
                            && row.kind != Kind::Unreadable
                    })
                    .count();
                ui.strong(format!("{} decoded    •    {} unreadable    •    {changes} changes    •    {duplicates} duplicate or similarity findings",r.snapshot.files.len(),r.errors));
                if r.similar_skipped > 0 {
                    ui.label(format!("{} short tracks or unavailable fingerprints. Check FFmpeg Chromaprint support.",r.similar_skipped));
                }
                ui.horizontal_wrapped(|ui| {
                    for (i, name) in [
                        "Findings",
                        "Changes",
                        "Duplicates",
                        "All results",
                        "Spectrum",
                    ]
                    .iter()
                    .enumerate()
                    {
                        ui.selectable_value(&mut panel.filter, i, *name);
                    }
                    ui.label("Filter");
                    ui.text_edit_singleline(&mut panel.search);
                });
                let q = panel.search.to_lowercase();
                let rows: Vec<_> = r
                    .rows
                    .iter()
                    .filter(|row| {
                        let include = match panel.filter {
                            0 => !matches!(row.kind, Kind::Unchanged | Kind::Scanned),
                            1 => {
                                !row.kind.duplicate()
                                    && !matches!(
                                        row.kind,
                                        Kind::Unchanged | Kind::Scanned | Kind::Spectrum
                                    )
                            }
                            2 => row.kind.duplicate(),
                            4 => row.kind == Kind::Spectrum,
                            _ => true,
                        };
                        include
                            && (q.is_empty()
                                || row.path.to_string_lossy().to_lowercase().contains(&q)
                                || row.detail.to_lowercase().contains(&q)
                                || row.kind.title().to_lowercase().contains(&q))
                    })
                    .collect();
                ui.separator();
                if rows.is_empty() {
                    ui.label("No matching findings.");
                }
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height(
                        (ctx.screen_rect().height()
                            - if panel.pair.is_some() { 455. } else { 395. })
                        .clamp(90., 360.),
                    )
                    .show_rows(ui, 22., rows.len(), |ui, range| {
                        for i in range {
                            let row = rows[i];
                            ui.horizontal(|ui| {
                                let text = RichText::new(row.kind.title());
                                let text = if matches!(
                                    row.kind,
                                    Kind::Audio | Kind::Missing | Kind::Unreadable
                                ) {
                                    text.color(ui.visuals().error_fg_color)
                                } else {
                                    text
                                };
                                ui.add_sized([166., 22.], Label::new(text).truncate());
                                let path = row.path.display().to_string();
                                ui.add_sized([width * 0.29, 22.], Label::new(&path).truncate())
                                    .on_hover_ui(|ui| {
                                        ui.label(path);
                                        if let Some(e) = r
                                            .snapshot
                                            .files
                                            .get(&row.path)
                                            .filter(|e| !e.chart.is_empty())
                                        {
                                            ui.label(format!(
                                                "First channel • 0–{} Hz ↑ • time → • −90 to 0 dB",
                                                e.rate / 2
                                            ));
                                            let (rect, _) = ui.allocate_exact_size(
                                                eg::vec2(384., 128.),
                                                eg::Sense::hover(),
                                            );
                                            let dx = 384. / e.chart.len() as f32;
                                            for (i, col) in e.chart.iter().enumerate() {
                                                for (j, &v) in col.iter().enumerate() {
                                                    let pos = rect.left_bottom()
                                                        + eg::vec2(
                                                            i as f32 * dx,
                                                            -4. * (j + 1) as f32,
                                                        );
                                                    ui.painter().rect_filled(
                                                        eg::Rect::from_min_size(
                                                            pos,
                                                            eg::vec2(dx, 4.),
                                                        ),
                                                        0.,
                                                        eg::Color32::from_rgb(
                                                            v,
                                                            v.saturating_sub(128).saturating_mul(2),
                                                            90,
                                                        ),
                                                    );
                                                }
                                            }
                                        }
                                    });
                                ui.add_sized(
                                    [width * 0.71 - 275., 22.],
                                    Label::new(&row.detail).truncate(),
                                )
                                .on_hover_text(&row.detail);
                                if let Some(other) = &row.other {
                                    if ui.small_button("Compare").clicked() {
                                        panel.pair = Some((row.path.clone(), other.clone()));
                                    }
                                }
                            });
                        }
                    });
                ui.separator();
                if let Some((a, b)) = &panel.pair {
                    ui.label(comparison(&r.snapshot.files[a], &r.snapshot.files[b]));
                    for (label, p) in [("A", a), ("B", b)] {
                        ui.horizontal(|ui| {
                            ui.strong(label);
                            self.player.preview(ui, &panel.root.join(p));
                            let line =
                                format!("{} • {}", p.display(), r.snapshot.files[p].summary());
                            ui.add_sized([width - 115., 22.], Label::new(&line).truncate())
                                .on_hover_text(line);
                        });
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            r.errors == 0 && !r.snapshot.files.is_empty(),
                            Button::new("Save new baseline"),
                        )
                        .on_hover_text(
                            "Writes the scan to the filename above. Never replaces a file.",
                        )
                        .clicked()
                    {
                        let path = panel.root.join(&panel.filename);
                        panel.notice = match save(&path, r) {
                            Ok(()) => format!("Saved {}", path.display()),
                            Err(e) => format!("Cannot save baseline • {e:#}"),
                        };
                    }
                    if ui.button("Export full CSV report").clicked() {
                        panel.notice = match export_report(r) {
                            Ok(p) => format!("Saved {}", p.display()),
                            Err(e) => format!("{e:#}"),
                        };
                    }
                    ui.label("Use a new .json filename to keep an additional snapshot.");
                });
            }
            if !busy && ui.button("Close").clicked() {
                if panel.pair.is_some() {
                    self.player.stop();
                    panel.pair = None;
                }
                panel.open = false;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    fn make(path: &Path, hz: u32) -> Result<()> {
        ensure!(
            Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    &format!("sine=frequency={hz}:duration=0.2"),
                    "-y"
                ])
                .arg(path)
                .status()?
                .success(),
            "fixture"
        );
        Ok(())
    }
    fn scan(root: &Path, b: Option<&Path>) -> Result<Report> {
        run(root, b, false, &AtomicBool::new(false), |_| {})
    }
    #[test]
    fn compare_real_files() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = d.path();
        let base = root.join(".baseline.json");
        for (i, name) in ["tag", "sound", "moved", "missing", "bad", "same"]
            .iter()
            .enumerate()
        {
            make(&root.join(format!("{name}.flac")), 440 + i as u32 * 100)?;
        }
        let hidden = root.join(".groovetag-backups");
        fs::create_dir(&hidden)?;
        fs::write(hidden.join("ignore.flac"), b"ignored")?;
        let initial = scan(root, None)?;
        assert_eq!(initial.snapshot.files.len(), 6);
        save(&base, &initial)?;
        assert!(save(&base, &initial).is_err());
        let original = fs::read(&base)?;
        let mut pristine = scan(root, Some(&base))?;
        assert_eq!(exit_code(&pristine), 0);
        pristine.rows[0].kind = Kind::Audio;
        assert_eq!(exit_code(&pristine), 1);
        let song = read(&root.join("tag.flac"))?;
        let mut tags = song.tags.clone();
        tags[1] = "Été".into();
        apply(
            root,
            &Job {
                dest: song.path.clone(),
                song,
                tags,
                target: None,
            },
            None,
        )?;
        make(&root.join("sound.flac"), 977)?;
        fs::rename(root.join("moved.flac"), root.join("renamed.flac"))?;
        fs::remove_file(root.join("missing.flac"))?;
        fs::write(root.join("bad.flac"), b"corrupt")?;
        fs::copy(root.join("same.flac"), root.join("extra.flac"))?;
        let result = scan(root, Some(&base))?;
        assert_eq!(result.errors, 1);
        assert_eq!(exit_code(&result), 2);
        for (k, path) in [
            (Kind::Metadata, "tag"),
            (Kind::Audio, "sound"),
            (Kind::Moved, "renamed"),
            (Kind::Missing, "missing"),
            (Kind::Unreadable, "bad"),
            (Kind::New, "extra"),
            (Kind::Unchanged, "same"),
            (Kind::Copy, "same"),
        ] {
            assert!(
                result
                    .rows
                    .iter()
                    .any(|r| r.kind == k && r.path == PathBuf::from(format!("{path}.flac"))),
                "{k:?} {path}"
            );
        }
        assert_eq!(result.rows.len(), 8);
        assert!(save(&root.join("invalid.json"), &result).is_err());
        assert_eq!(fs::read(&base)?, original);
        assert!(export_report(&result)?.is_file());
        let mut doc: Document = serde_json::from_slice(&original)?;
        doc.snapshot.created += 1;
        fs::write(&base, serde_json::to_vec(&doc)?)?;
        assert!(load(&base, root).is_err());
        Ok(())
    }
    #[test]
    fn compare_cross_format() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let src = root.join("a.flac");
        ensure!(
            Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "aevalsrc=0.35*sin(2*PI*(300+100*sin(t*2))*t)+0.15*sin(2*PI*450*t):d=20",
                    "-sample_fmt",
                    "s32"
                ])
                .arg(&src)
                .status()?
                .success(),
            "audio"
        );
        for name in ["b.wav", "c.mp3"] {
            ensure!(
                Command::new("ffmpeg")
                    .args(["-v", "error", "-i"])
                    .arg(&src)
                    .args(if name == "b.wav" {
                        ["-c:a", "pcm_s24le"]
                    } else {
                        ["-c:a", "libmp3lame"]
                    })
                    .arg(root.join(name))
                    .status()?
                    .success(),
                "encode"
            );
        }
        let r = run(root, None, true, &AtomicBool::new(false), |_| {})?;
        assert_eq!(r.errors, 0);
        assert!(r.rows.iter().any(|x| x.kind == Kind::Samples));
        if identify(&src).is_ok() {
            assert_eq!(r.similar_skipped, 0);
            assert!(r.rows.iter().any(|x| x.kind == Kind::Similar));
        }
        assert!(!related(&[0; 100], &[0; 100]));
        assert!(run(root, None, false, &AtomicBool::new(true), |_| {}).is_err());
        Ok(())
    }
}

#[test]
fn parallel_matches_serial_and_offset_is_bounded() -> Result<()> {
    let dir = tempfile::tempdir()?;
    for i in 0..4 {
        let file = dir.path().join(format!("{i}.flac"));
        ensure!(
            std::process::Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    &format!("sine=frequency={}:duration=6", 440 + 100 * i)
                ])
                .arg(&file)
                .status()?
                .success(),
            "fixture"
        );
    }
    let stop = AtomicBool::default();
    let start = std::time::Instant::now();
    let one = run(dir.path(), None, false, &stop, |_| {})?;
    eprintln!("Serial {:?}", start.elapsed());
    let start = std::time::Instant::now();
    let many = run_options(
        dir.path(),
        None,
        false,
        Some(Default::default()),
        3,
        &stop,
        |_| {},
    )?;
    eprintln!("Parallel with spectrum {:?}", start.elapsed());
    assert_eq!(many.errors, 0);
    assert_eq!(
        many.rows
            .iter()
            .filter(|r| r.kind == Kind::Spectrum)
            .count(),
        4
    );
    assert_eq!(
        serde_json::to_vec(&one.snapshot.files)?,
        serde_json::to_vec(&many.snapshot.files)?
    );
    let fp: Vec<u32> = (0..100u32).map(|v| v.wrapping_mul(2654435761)).collect();
    assert!(related(&fp, &fp[4..]));
    assert!(!related(&fp, &fp[5..]));
    Ok(())
}
#[test]
fn longer_alignment() {
    let a: Vec<_> = (0..220u32).map(|v| v.wrapping_mul(2654435761)).collect();
    assert_eq!(recording_shift(&a, &a[20..]), Some(20));
    assert_eq!(recording_shift(&a[20..], &a), Some(-20));
    assert_eq!(recording_shift(&a, &a[25..]), None);
    assert_eq!(recording_shift(&a[..100], &a[20..]), None);
    assert_eq!(recording_shift(&[5; 200], &[5; 200]), None);
}
