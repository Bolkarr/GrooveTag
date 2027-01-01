mod cue;
mod queue;
use super::*;
use library::integrity::digest;
use queue::Extras;
use std::{
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
struct Preset(
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
);
const PRESETS: &[Preset] = &[
    Preset(
        "MP3 • 320 kbps CBR",
        "mp3",
        "mp3",
        &["-c:a", "libmp3lame", "-b:a", "320k"],
    ),
    Preset(
        "MP3 • V0 VBR",
        "mp3",
        "mp3",
        &["-c:a", "libmp3lame", "-q:a", "0"],
    ),
    Preset(
        "MP3 • V2 VBR",
        "mp3",
        "mp3",
        &["-c:a", "libmp3lame", "-q:a", "2"],
    ),
    Preset(
        "MP3 • 256 kbps CBR",
        "mp3",
        "mp3",
        &["-c:a", "libmp3lame", "-b:a", "256k"],
    ),
    Preset(
        "MP3 • 192 kbps CBR",
        "mp3",
        "mp3",
        &["-c:a", "libmp3lame", "-b:a", "192k"],
    ),
    Preset(
        "FLAC • lossless",
        "flac",
        "flac",
        &["-c:a", "flac", "-compression_level", "8"],
    ),
    Preset("Apple Lossless • M4A", "m4a", "alac", &["-c:a", "alac"]),
    Preset(
        "WAV • 24-bit PCM",
        "wav",
        "pcm_s24le",
        &["-c:a", "pcm_s24le"],
    ),
];
pub(crate) struct Stream {
    pub(crate) bits: u32,
    pub(crate) codec: String,
    pub(crate) rate: u64,
    pub(crate) channels: u64,
    pub(crate) art: bool,
    pub(crate) tags: serde_json::Value,
    pub(crate) declared_samples: Option<u64>,
}
pub(crate) fn probe(path: &Path) -> Result<Stream> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-show_streams",
            "-show_format",
            "-of",
            "json",
            "-i",
        ])
        .arg(path)
        .output()
        .context("Install FFprobe")?;
    ensure!(
        out.status.success() && out.stderr.is_empty(),
        "Unreadable input"
    );
    let data: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    let streams = data["streams"].as_array().context("Missing streams")?;
    let mut audio = streams.iter().filter(|s| s["codec_type"] == "audio");
    let a = audio.next().context("No audio")?;
    ensure!(
        audio.next().is_none()
            && streams
                .iter()
                .all(|s| s["codec_type"] == "audio" || s["disposition"]["attached_pic"] == 1),
        "Expected one audio stream and optional artwork"
    );
    Ok(Stream {
        bits: a["bits_per_raw_sample"]
            .as_str()
            .and_then(|s| s.parse().ok())
            .unwrap_or_default(),
        codec: a["codec_name"].as_str().unwrap_or_default().into(),
        rate: a["sample_rate"]
            .as_str()
            .context("Missing sample rate")?
            .parse()?,
        channels: a["channels"].as_u64().context("Missing channels")?,
        art: streams.len() > 1,
        tags: data["format"]["tags"].clone(),
        declared_samples: if a["codec_name"] == "flac"
            && a["time_base"] == format!("1/{}", a["sample_rate"].as_str().unwrap_or_default())
        {
            a["duration_ts"].as_u64().filter(|n| *n > 0)
        } else {
            None
        },
    })
}
pub(crate) fn ffmpeg(path: &Path) -> Command {
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-nostdin",
        "-v",
        "error",
        "-xerror",
        "-err_detect",
        "explode",
        "-threads",
        "1",
        "-filter_threads",
        "1",
        "-protocol_whitelist",
        "file",
        "-i",
    ])
    .arg(path)
    .args(["-map", "0:a:0", "-threads:a", "1"]);
    cmd
}
pub(crate) fn pcm(path: &Path) -> Result<(u64, Vec<u8>)> {
    pcm_observed(path, |_| {})
}
pub(crate) fn pcm_observed(path: &Path, mut observe: impl FnMut(&[u8])) -> Result<(u64, Vec<u8>)> {
    use sha2::{Digest, Sha256};
    let errors = tempfile::tempfile()?;
    let mut child = ffmpeg(path)
        .stderr(errors.try_clone()?)
        .args(["-c:a", "pcm_s32le", "-f", "s32le", "pipe:1"])
        .stdout(Stdio::piped())
        .spawn()?;
    let mut h = Sha256::new();
    let bytes = (|| -> std::io::Result<u64> {
        use std::io::Read;
        let mut pipe = child.stdout.take().unwrap();
        let mut data = [0u8; 32768];
        let mut count = 0;
        loop {
            let n = pipe.read(&mut data)?;
            if n == 0 {
                break;
            }
            h.update(&data[..n]);
            observe(&data[..n]);
            count += n as u64;
        }
        Ok(count)
    })();
    let success = child.wait()?.success();
    let bytes = bytes?;
    ensure!(
        success && bytes > 0 && errors.metadata()?.len() == 0,
        "Audio decoding failed"
    );
    Ok((bytes, h.finalize().to_vec()))
}

fn mp3_rate(rate: u64) -> u64 {
    if matches!(rate, 48000 | 96000 | 192000) {
        48000
    } else {
        44100
    }
}
// Hash packet payloads only. ID3, padding and the seek header belong to the container.
fn packets(path: &Path, reference: Option<(&Preset, u64)>, picture: bool) -> Result<String> {
    let mut cmd = if picture {
        let mut cmd = Command::new("ffmpeg");
        cmd.args([
            "-nostdin",
            "-v",
            "error",
            "-xerror",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(path)
        .args(["-map", "0:v:0", "-frames:v", "1", "-c:v", "copy"]);
        cmd
    } else {
        ffmpeg(path)
    };
    if let Some((preset, rate)) = reference {
        cmd.args(preset.3).arg("-ar").arg(rate.to_string());
    } else if !picture {
        cmd.args(["-c:a", "copy"]);
    }
    let result = cmd
        .args(["-f", "hash", "-hash", "sha256", "pipe:1"])
        .output()?;
    ensure!(
        result.status.success() && result.stderr.is_empty(),
        "Packet verification failed"
    );
    let text = String::from_utf8(result.stdout)?;
    let hash = text
        .trim()
        .strip_prefix("SHA256=")
        .context("Missing packet checksum")?;
    ensure!(
        hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && hash != "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        "Empty or invalid packet checksum"
    );
    Ok(hash.to_owned())
}
fn field<'a>(tags: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    tags.as_object()?
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))?
        .1
        .as_str()
        .filter(|v| !v.is_empty())
}
fn publish(stage: &Path, dest: &Path, expected: [u8; 32]) -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    let dir = fs::File::open(dest.parent().context("Missing destination folder")?)?;
    let id = stage.symlink_metadata()?;
    fs::hard_link(stage, dest).context("Cannot publish output without overwriting")?;
    let check = (|| -> Result<()> {
        dir.sync_all()?;
        ensure!(
            digest(dest)? == expected,
            "Installed copy checksum mismatch"
        );
        Ok(())
    })();
    if let Err(error) = check {
        let current = dest.symlink_metadata()?;
        ensure!(
            current.ino() == id.ino() && current.dev() == id.dev(),
            "Output was replaced externally during verification — inspect {}",
            dest.display()
        );
        fs::remove_file(dest).context("Could not remove unverified output")?;
        dir.sync_all()?;
        return Err(error);
    }
    Ok(())
}
#[cfg(test)]
fn convert(src: &Path, dest: &Path, p: &Preset, stop: &AtomicBool) -> Result<String> {
    ensure!(!dest.try_exists()?, "Destination exists");
    render(src, dest, p, stop, false)
}
#[cfg(test)]
fn render(src: &Path, dest: &Path, p: &Preset, stop: &AtomicBool, reuse: bool) -> Result<String> {
    render_with(src, dest, p, stop, reuse, Extras::default())
}
fn render_with(
    src: &Path,
    dest: &Path,
    p: &Preset,
    stop: &AtomicBool,
    reuse: bool,
    extras: Extras,
) -> Result<String> {
    ensure!(reuse || !dest.try_exists()?, "Destination exists");
    ensure!(
        p.1 != "wav" || (!extras.gain && extras.limit == 0),
        "WAV does not support portable art or gain"
    );
    let before = digest(src)?;
    let input = probe(src)?;
    ensure!(
        matches!(
            input.codec.as_str(),
            "flac"
                | "alac"
                | "ape"
                | "pcm_u8"
                | "pcm_s16le"
                | "pcm_s16be"
                | "pcm_s24le"
                | "pcm_s24be"
                | "pcm_s32le"
                | "pcm_s32be"
        ),
        "{} is not an approved lossless source",
        input.codec
    );
    let mp3 = p.2 == "mp3";
    if mp3 {
        ensure!(
            (1..=2).contains(&input.channels),
            "MP3 requires mono or stereo"
        );
    }
    if reuse && dest.try_exists()? {
        ensure!(
            src.canonicalize()? != dest.canonicalize()? && dest.symlink_metadata()?.is_file(),
            "Unsafe existing destination"
        );
        let old = digest(dest)?;
        queue::adapt(src, dest, extras, false)?;
        verify_with(src, dest, p, &input, extras)?;
        ensure!(
            digest(src)? == before && digest(dest)? == old,
            "File changed during verification"
        );
        return Ok(format!(
            "Reused verified output • Source SHA-256 {}\nOutput SHA-256 {}",
            before
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>(),
            old.iter().map(|b| format!("{b:02x}")).collect::<String>()
        ));
    }
    let dir = dest.parent().context("No destination directory")?;
    fs::create_dir_all(dir)?;
    let tmp = tempfile::tempdir_in(dir)?;
    let stage = tmp.path().join(format!("track.{}", p.1));
    let mut cmd = ffmpeg(src);
    let copy_art = input.art && p.1 != "wav";
    if copy_art {
        cmd.args([
            "-map",
            "0:v:0",
            "-c:v",
            "copy",
            "-disposition:v:0",
            "attached_pic",
        ]);
    }
    cmd.args(["-map_metadata", "0"]).args(p.3);
    if mp3 {
        cmd.args([
            "-id3v2_version",
            "3",
            "-ar",
            &mp3_rate(input.rate).to_string(),
        ]);
    }
    let out = cmd.arg("-n").arg(&stage).output()?;
    ensure!(
        out.status.success() && out.stderr.is_empty(),
        "Encoding failed • {}",
        String::from_utf8_lossy(&out.stderr)
            .chars()
            .take(300)
            .collect::<String>()
    );
    ensure!(!stop.load(Ordering::Acquire), "Cancelled");
    queue::adapt(src, &stage, extras, true)?;
    let hash = library::integrity::synced(&stage)?;
    verify_with(src, &stage, p, &input, extras)?;
    ensure!(digest(src)? == before, "Source changed");
    ensure!(!stop.load(Ordering::Acquire), "Cancelled");
    publish(&stage, dest, hash)?;
    let hex = |data: [u8; 32]| data.iter().map(|v| format!("{v:02x}")).collect::<String>();
    Ok(format!(
        "Source SHA-256 {}\nOutput SHA-256 {}",
        hex(before),
        hex(hash)
    ))
}
#[cfg(test)]
fn verify(src: &Path, stage: &Path, p: &Preset, input: &Stream) -> Result<()> {
    verify_with(src, stage, p, input, Extras::default())
}
fn verify_with(src: &Path, stage: &Path, p: &Preset, input: &Stream, extras: Extras) -> Result<()> {
    let mp3 = p.2 == "mp3";
    let copy_art = input.art && p.1 != "wav";
    let output = probe(stage)?;
    ensure!(
        output.codec == p.2 && input.channels == output.channels && (!copy_art || output.art),
        "Output stream or artwork mismatch"
    );
    let original = pcm(src)?;
    let encoded = pcm(stage)?;
    for (info, bytes) in [(input, original.0), (&output, encoded.0)] {
        if let Some(n) = info.declared_samples {
            ensure!(
                n as u128 * info.channels as u128 * 4 == bytes as u128,
                "FLAC sample count differs from header"
            );
        }
    }
    if mp3 {
        let rate = mp3_rate(input.rate);
        ensure!(output.rate == rate, "MP3 sample rate mismatch");
        ensure!(
            packets(src, Some((p, rate)), false)? == packets(stage, None, false)?,
            "MP3 audio differs from a fresh encode at the selected preset"
        );
        let seconds = |bytes: u64, s: &Stream| bytes as f64 / (4 * s.channels * s.rate) as f64;
        ensure!(
            (seconds(original.0, &input) - seconds(encoded.0, &output)).abs() < 0.05,
            "Duration mismatch"
        );
    } else {
        ensure!(
            input.rate == output.rate && original == encoded,
            "Lossless sample comparison failed • output discarded"
        );
    }

    if copy_art && extras.limit == 0 {
        ensure!(
            packets(src, None, true)? == packets(stage, None, true)?,
            "Embedded picture differs from source"
        );
    }
    for key in ["artist", "album", "title"] {
        if let Some(v) = field(&input.tags, key) {
            ensure!(
                field(&output.tags, key) == Some(v),
                "Could not verify {key}"
            );
        }
    }
    Ok(())
}
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Profile {
    extras: Extras,
    workers: usize,
    location: u8,
    template: String,
    preset: String,
    folder: String,
    pattern: String,
    playlist: bool,
    reuse: bool,
}
fn playlist(base: &Path, jobs: &[(PathBuf, PathBuf)]) -> Result<()> {
    let mut data = String::from("#EXTM3U\n");
    for (_, dest) in jobs {
        let rel = dest
            .strip_prefix(base)?
            .to_str()
            .context("Playlist requires UTF-8")?;
        ensure!(!rel.contains(['\r', '\n']), "Invalid playlist path");
        data.push_str("./");
        data.push_str(rel);
        data.push('\n');
    }
    let path = base.join("GrooveTag.m3u8");
    if path.try_exists()? {
        ensure!(
            path.symlink_metadata()?.is_file() && fs::read(&path)? == data.as_bytes(),
            "Different playlist exists • choose another folder"
        );
        return Ok(());
    }
    archive::export(&path, data.as_bytes())
}
struct ExportPlan {
    extras: Extras,
    base: PathBuf,
    jobs: Vec<(PathBuf, PathBuf)>,
    preset: &'static Preset,
    reuse: bool,
    write_list: bool,
}
#[derive(Default)]
pub struct Converter {
    extras: Extras,
    pause: Arc<AtomicBool>,
    total: usize,
    done: usize,
    started: Option<std::time::Instant>,
    tuning: Option<Receiver<Result<(usize, String)>>>,
    queue: Vec<ExportPlan>,
    scope: Scope,
    workers: usize,
    location: u8,
    template: String,
    pub open: bool,
    format: usize,
    name: String,
    pattern: String,
    playlist: bool,
    reuse: bool,
    path: String,
    pending: Option<Receiver<String>>,
    stop: Arc<AtomicBool>,
    log: Vec<String>,
    report: String,
}
#[cfg(test)]
fn plan(root: &Path, files: &[Song], path: &str, p: &Preset) -> Result<Vec<(PathBuf, PathBuf)>> {
    layout(root, files, path, p, "", false)
}
#[cfg(test)]
fn layout(
    root: &Path,
    files: &[Song],
    path: &str,
    p: &Preset,
    pattern: &str,
    reuse: bool,
) -> Result<Vec<(PathBuf, PathBuf)>> {
    scoped_layout(root, files, path, p, pattern, reuse, Scope::Checked, None)
}
fn scoped_layout(
    root: &Path,
    files: &[Song],
    path: &str,
    p: &Preset,
    pattern: &str,
    reuse: bool,
    scope: Scope,
    focus: Option<&PathBuf>,
) -> Result<Vec<(PathBuf, PathBuf)>> {
    let base = root.join(path);
    ensure!(!path.trim().is_empty(), "Choose an output folder");
    let mut seen = std::collections::HashSet::new();
    let sources: std::collections::HashSet<_> = files
        .iter()
        .filter(|s| scope.includes(s, focus))
        .map(|s| s.path.as_path())
        .collect();
    let mut jobs = vec![];
    for s in files.iter().filter(|s| scope.includes(s, focus)) {
        let rel = if pattern.trim().is_empty() {
            s.path.strip_prefix(root)?.to_owned()
        } else {
            mask(s, pattern, &mut s.tags.clone(), false, jobs.len() + 1)?
        };
        ensure!(
            rel.components()
                .all(|c| matches!(c, std::path::Component::Normal(_))),
            "Invalid relative path"
        );
        let dest = base.join(rel).with_extension(p.1);
        ensure!(
            !sources.contains(dest.as_path()),
            "Output overlaps library file • {}",
            dest.display()
        );
        ensure!(
            seen.insert(dest.clone()) && (reuse || !dest.try_exists()?),
            "Output conflict • {}",
            dest.display()
        );
        jobs.push((s.path.clone(), dest));
    }
    ensure!(!jobs.is_empty(), "Check one or more tracks first");
    Ok(jobs)
}
fn destination(
    root: &Path,
    mode: u8,
    template: &str,
    format: usize,
    custom: &str,
) -> Result<PathBuf> {
    match mode {
        1 => Ok(root.to_owned()),
        2 => {
            let folder = root
                .file_name()
                .and_then(|n| n.to_str())
                .context("Choose a named source folder")?;
            let suffix = [
                "MP3 320", "MP3 V0", "MP3 V2", "MP3 256", "MP3 192", "FLAC", "ALAC", "WAV 24",
            ][format];
            let name = template
                .replace("{format}", suffix)
                .replace("{folder}", folder);
            ensure!(
                !name.trim().is_empty()
                    && !name.starts_with('.')
                    && !name.contains(['/', '\\', '\0'])
                    && name != folder,
                "Choose a distinct single folder name"
            );
            Ok(root.with_file_name(name))
        }
        _ => {
            ensure!(!custom.trim().is_empty(), "Choose an output folder");
            Ok(root.join(custom))
        }
    }
}
pub(crate) fn cpu_count() -> usize {
    std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1)
}
pub(crate) fn parallel(
    total: usize,
    workers: usize,
    stop: &AtomicBool,
    run: impl Fn(usize) -> bool + Sync,
) -> usize {
    use std::sync::atomic::AtomicUsize;
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..workers.max(1).min(total) {
            scope.spawn(|| {
                while !stop.load(Ordering::Acquire) {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= total {
                        break;
                    }
                    if run(i) {
                        done.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    done.into_inner()
}
impl Converter {
    fn extra_options(&mut self, ui: &mut Ui, songs: &[Song], focus: Option<&PathBuf>) {
        let c = self;
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut c.extras.gain, "Track ReplayGain");
            ui.checkbox(&mut c.extras.lrc, "Copy matching .lrc");
            ui.label("Cover limit");
            ComboBox::from_id_salt("art_limit")
                .selected_text(if c.extras.limit == 0 {
                    "Original".to_string()
                } else {
                    format!("{} px", c.extras.limit)
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut c.extras.limit, 0, "Original");
                    for n in [300, 500, 600, 1000, 1500] {
                        ui.selectable_value(&mut c.extras.limit, n, format!("{n} px"));
                    }
                });
            if ui
                .add_enabled(c.tuning.is_none(), Button::new("Suggest workers"))
                .clicked()
            {
                if let Some(s) = songs.iter().find(|s| c.scope.includes(s, focus)) {
                    let path = s.path.clone();
                    let (tx, rx) = channel();
                    c.tuning = Some(rx);
                    std::thread::spawn(move || {
                        let _ = tx.send(queue::tune(&path));
                    });
                } else {
                    c.report = "Select a source first".into();
                }
            }
        });
    }
    fn queue_options(&mut self, ui: &mut Ui) {
        let c = self;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!c.queue.is_empty(), Button::new("Save queue"))
                .on_hover_text(
                    "Replace the saved queue with this preview. Saved until explicitly cleared.",
                )
                .clicked()
            {
                c.report = match queue::save(&queue::path(), &c.queue) {
                    Ok(()) => {
                        "Queue saved • Restore after restart to recheck finished outputs".into()
                    }
                    Err(e) => format!("{e:#}"),
                };
            }
            if ui
                .add_enabled(c.queue.is_empty(), Button::new("Restore queue"))
                .clicked()
            {
                match queue::restore(&queue::path()) {
                    Ok(q) => {
                        c.queue = q;
                        c.report =
                            "Review destinations • Existing files will be verified again".into()
                    }
                    Err(e) => c.report = format!("Cannot restore • {e:#}"),
                }
            }
            if ui.button("Forget saved queue").clicked() {
                c.report = match fs::remove_file(queue::path()) {
                    Ok(()) => "Saved queue removed • Audio untouched".into(),
                    Err(e) => e.to_string(),
                };
            }
        });
    }
    fn cue_button(&mut self, ui: &mut Ui, songs: &[Song], focus: Option<&PathBuf>) -> bool {
        let c = self;
        if c.queue.is_empty() {
            let mut chosen = songs.iter().filter(|s| c.scope.includes(s, focus));
            if let Some(song) = chosen.next().filter(|s| {
                chosen.next().is_none()
                    && s.path
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("flac"))
            }) {
                if ui
                    .button("Split single FLAC by matching .cue")
                    .on_hover_text("Create a new .tracks folder beside the source. Uses INDEX 01 boundaries and ignores conversion profiles.")
                    .clicked()
                {
                    c.split(song.path.clone());
                    return true;
                }
            }
        }
        false
    }
    fn split(&mut self, src: PathBuf) {
        self.total = 1;
        self.done = 0;
        self.started = Some(std::time::Instant::now());
        self.pause = Arc::default();
        self.stop = Arc::default();
        self.report.clear();
        let (tx, rx) = channel();
        self.pending = Some(rx);
        let pause = self.pause.clone();
        let stop = self.stop.clone();
        std::thread::spawn(move || {
            if let Err(e) = cue::split(&src, &stop, &pause, &tx) {
                let _ = tx.send(format!("CUE split stopped • {e:#}"));
            }
        });
    }
}
impl App {
    pub fn open_convert(&mut self) {
        self.converter.scope = Scope::for_app(self);
        let c = &mut self.converter;
        c.open = true;
        if c.workers == 0 {
            c.workers = cpu_count().min(8);
            c.template = "{folder} [{format}]".into();
            c.location = 2;
        }
    }
    pub fn conversion_dialog(&mut self, ctx: &eg::Context) {
        let c = &mut self.converter;
        if !c.open {
            return;
        }
        if let Some(rx) = &c.tuning {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            match rx.try_recv() {
                Ok(Ok((workers, msg))) => {
                    c.workers = workers;
                    c.report = msg;
                    c.tuning = None
                }
                Ok(Err(e)) => {
                    c.report = e.to_string();
                    c.tuning = None
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => c.tuning = None,
                _ => {}
            }
        }
        if let Some(rx) = &c.pending {
            ctx.request_repaint_after(std::time::Duration::from_millis(160));
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                c.stop.store(true, Ordering::Release);
            }
            loop {
                match rx.try_recv() {
                    Ok(line) => {
                        if line.starts_with("Verified •") {
                            c.done += 1;
                        }
                        c.log.push(line)
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(_) => {
                        c.pending = None;
                        break;
                    }
                }
            }
        }
        if c.path.is_empty() && c.log.is_empty() && !ctx.wants_keyboard_input() {
            c.path = "Converted".into();
        }
        let profiles = &mut self.browser.prefs.exports;
        let size = vec2(840., 560.);
        Window::new("Convert lossless files")
            .collapsible(false)
            .resizable(true)
            .default_size(size)
            .min_size(size)
            .default_pos(ctx.screen_rect().center() - size * 0.5)
            .show(ctx, |ui| {
                    ui.set_min_size(ui.available_size());
                    let mut footer = false;
                    let mut cancel = false;
                    ui.label("FLAC, ALAC, APE or integer PCM tracks • Originals stay in place");
                    let busy = c.pending.is_some();
                    ui.add_enabled_ui(!busy, |ui| {
                        c.scope.ui(ui, &self.songs, self.browser.focus.as_ref());
                        ui.horizontal(|ui| {
                            ui.label("Profile");
                            ComboBox::from_id_salt("export_profiles").selected_text("Load…").show_ui(ui, |ui| {
                                for (name, v) in profiles.iter() {
                                    if ui.button(name).clicked() {
                                        if let Some(n) = PRESETS.iter().position(|p| p.0 == v.preset) {
                                            c.format = n;
                                            c.extras = v.extras;
                                            if v.workers > 0 {
                                                c.workers = v.workers.min(cpu_count());
                                            }
                                            c.path = v.folder.clone();
                                            c.location = v.location;
                                            c.template = v.template.clone();
                                            c.pattern = v.pattern.clone();
                                            c.reuse = v.reuse;
                                            c.playlist = v.playlist;
                                            c.name = name.clone();
                                        }
                                        ui.close_menu();
                                    }
                                }
                            });
                            ui.add(TextEdit::singleline(&mut c.name).hint_text("Car, phone, home…").desired_width(160.));
                            let name = c.name.trim();
                            if ui
                                .add_enabled(
                                    !name.is_empty(),
                                    Button::new(if profiles.contains_key(name) { "Update profile" } else { "Save profile" }),
                                )
                                .clicked()
                            {
                                profiles.insert(
                                    name.into(),
                                    Profile {
                                        extras: c.extras,
                                        workers: c.workers,
                                        preset: PRESETS[c.format].0.into(),
                                        folder: c.path.clone(),
                                        location: c.location,
                                        template: c.template.clone(),
                                        pattern: c.pattern.clone(),
                                        playlist: c.playlist,
                                        reuse: c.reuse,
                                    },
                                );
                            }
                            if ui.add_enabled(profiles.contains_key(name), Button::new("Remove profile")).clicked() {
                                profiles.remove(name);
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Path mask");
                            ui.add(
                                TextEdit::singleline(&mut c.pattern)
                                    .hint_text("Blank keeps paths • %1/%3/%6 - %2")
                                    .desired_width(330.),
                            );
                            ui.checkbox(&mut c.reuse, "Recheck existing");
                            ui.checkbox(&mut c.playlist, "M3U8 playlist");
                        });
                        ui.horizontal(|ui| {
                            ui.label("Output format");
                            ComboBox::from_id_salt("preset").selected_text(PRESETS[c.format].0).show_ui(ui, |ui| {
                                for (i, p) in PRESETS.iter().enumerate() {
                                    ui.selectable_value(&mut c.format, i, p.0);
                                }
                            });
                        });
                        ui.horizontal(|ui| {
                            let mut same = c.location == 1;
                            if ui.checkbox(&mut same, "Save beside originals").changed() {
                                c.location = if same { 1 } else { 0 };
                            }
                            ui.radio_value(&mut c.location, 2, "New sibling folder");
                            ui.radio_value(&mut c.location, 0, "Custom path");
                            ui.label("Parallel files");
                            ui.add(DragValue::new(&mut c.workers).range(1..=cpu_count()));
                            ui.label(format!("of {} CPUs", cpu_count()));
                        });
                        c.extra_options(ui, &self.songs, self.browser.focus.as_ref());
                        if c.location == 2 {
                            ui.horizontal(|ui| {
                                ui.label("Folder name");
                                ui.text_edit_singleline(&mut c.template);
                                ui.label("{folder} and {format}");
                            });
                        } else if c.location == 0 {
                            ui.horizontal(|ui| {
                                ui.label("Output folder");
                                ui.add(TextEdit::singleline(&mut c.path).desired_width(570.));
                            });
                        } else {
                            ui.label("Original names and subfolders retained. Same-extension conversions are blocked.");
                        }
                    });
                    let preset = &PRESETS[c.format];
                    ui.label(if preset.1 == "mp3" {
                        "Lossy • Mono or stereo, 44.1 or 48 kHz. Compatible tags and first embedded image copied."
                    } else {
                        "Decoded samples must match exactly. Tags depend on format. WAV omits artwork."
                    });
                    ui.label("Existing files are never overwritten. Recheck verifies audio, main tags and cover before reuse.");
                    ui.label(if preset.2 == "mp3" {
                        "Required verification • Full decode and second MP3 encode for comparison"
                    } else {
                        "Required verification • Exact decoded audio comparison"
                    });
                    if !busy && c.log.is_empty() {
                        let mut start = false;
                        c.queue_options(ui);
                        if c.cue_button(ui, &self.songs, self.browser.focus.as_ref()) {
                            return;
                        }
                        if !c.queue.is_empty() {
                            ui.horizontal(|ui| {
                                start = ui.button(format!("Run {} queued exports", c.queue.len())).clicked();
                                if ui.button("Clear queue").clicked() {
                                    c.queue.clear();
                                    start = false;
                                }
                            });
                            ScrollArea::vertical().id_salt("queued").max_height(65.).show(ui, |ui| {
                                for e in &c.queue {
                                    ui.collapsing(format!("{} • {} tracks → {}", e.preset.0, e.jobs.len(), e.base.display()), |ui| {
                                        ui.label(format!(
                                            "Recheck {} • Track gain {} • Cover limit {} px (0 keeps original) • LRC {} • Playlist {}",
                                            e.reuse, e.extras.gain, e.extras.limit, e.extras.lrc, e.write_list
                                        ));
                                        for (src, dest) in &e.jobs {
                                            ui.label(format!("{} → {}", src.display(), dest.display()));
                                        }
                                    });
                                }
                            });
                        }
                        match destination(&self.root, c.location, &c.template, c.format, &c.path).and_then(|base| {
                            let jobs = scoped_layout(
                                &self.root,
                                &self.songs,
                                base.to_str().context("Output path requires UTF-8")?,
                                preset,
                                if c.location == 1 { "" } else { &c.pattern },
                                c.reuse,
                                c.scope,
                                self.browser.focus.as_ref(),
                            )?;
                            Ok((base, jobs))
                        }) {
                            Ok((base, jobs)) => {
                                ScrollArea::vertical()
                                    .id_salt("destinations")
                                    .scroll_bar_visibility(eg::scroll_area::ScrollBarVisibility::AlwaysVisible)
                                    .auto_shrink([false, false])
                                    .max_height((ui.available_height() - 64.).max(42.))
                                    .show_rows(
                                    ui,
                                    ui.text_style_height(&TextStyle::Body),
                                    jobs.len(),
                                    |ui, range| {
                                        for (a, b) in &jobs[range] {
                                            let text = format!("{} → {}", a.file_name().unwrap_or_default().to_string_lossy(), b.display());
                                            ui.add(Label::new(&text).truncate()).on_hover_text(&text);
                                        }
                                    },
                                );
                                footer = true;
                                let (direct, add) = ui.horizontal(|ui| {
                                    let direct = c.queue.is_empty() && ui.button(format!("Convert {} files", jobs.len())).clicked();
                                    cancel = ui.button("Cancel").clicked();
                                    (direct, ui.button("Add preview to queue").clicked())
                                }).inner;
                                if direct || add {
                                    let targets: std::collections::HashSet<_> = jobs.iter().map(|(_, dest)| dest).collect();
                                    if c.queue.iter().any(|q| {
                                        q.jobs.iter().any(|(_, dest)| targets.contains(dest)) || (q.write_list && c.playlist && q.base == base)
                                    }) {
                                        c.report = "Duplicate output or playlist in queue".into();
                                    } else {
                                        c.report.clear();
                                        c.queue.push(ExportPlan {
                                            extras: c.extras,
                                            base,
                                            jobs,
                                            preset,
                                            reuse: c.reuse,
                                            write_list: c.playlist,
                                        });
                                        start = direct;
                                    }
                                }
                            }
                            Err(e) => {
                                ui.label(e.to_string());
                            }
                        }
                        if start {
                            let queue = std::mem::take(&mut c.queue);
                            c.total = queue.iter().map(|p| p.jobs.len()).sum();
                            c.done = 0;
                            c.started = Some(std::time::Instant::now());
                            c.pause = Arc::default();
                            let pause = c.pause.clone();
                            c.log.clear();
                            c.report.clear();
                            let (tx, rx) = channel();
                            c.pending = Some(rx);
                            c.stop = Arc::default();
                            let stop = c.stop.clone();
                            let workers = c.workers;

                            std::thread::spawn(move || run_queue(queue, workers, stop, pause, tx));
                        }
                    }
                    if c.pending.is_some() {
                        ui.horizontal(|ui| {
                            let paused = c.pause.load(Ordering::Acquire);
                            if ui.button(if paused { "Resume" } else { "Pause after active files" }).clicked() {
                                c.pause.store(!paused, Ordering::Release);
                            }
                            let remaining = if c.done > 0 && !paused {
                                format!(
                                    " • ~{:.0} s left",
                                    c.started.unwrap().elapsed().as_secs_f64() * (c.total - c.done) as f64 / c.done as f64
                                )
                            } else {
                                String::new()
                            };
                            ui.add(
                                ProgressBar::new(c.done as f32 / c.total.max(1) as f32)
                                    .desired_width(270.)
                                    .text(format!("{} / {} verified{remaining}", c.done, c.total)),
                            );
                            if ui.button("Cancel after current verification").clicked() {
                                c.stop.store(true, Ordering::Release);
                            }
                        });
                    } else {
                        ui.horizontal(|ui| {
                            if !c.log.is_empty() && ui.button("Save verification report").clicked() {
                                let path = self.root.join(format!(
                                    "GrooveTag-verification-{}.txt",
                                    std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .unwrap_or_default()
                                        .as_millis()
                                ));
                                c.report = match archive::export(&path, c.log.join("\n").as_bytes()) {
                                    Ok(()) => format!("Saved {}", path.display()),
                                    Err(e) => format!("Report failed • {e}"),
                                };
                            }
                            if !c.log.is_empty() && ui.button("New conversion").clicked() {
                                c.report.clear();
                                c.log.clear();
                            }
                            if !footer {
                                cancel = ui.button("Cancel").clicked();
                            }
                        });
                    }
                    if cancel {
                        c.queue.clear();
                        c.open = false;
                        c.report.clear();
                        c.log.clear();
                        return;
                    }
                    if !c.report.is_empty() {
                        ui.label(&c.report);
                    }
                    ScrollArea::vertical()
                        .id_salt("conversion-log")
                        .stick_to_bottom(true)
                        .max_height(138.)
                        .show(ui, |ui| {
                            for line in &c.log {
                                ui.label(line);
                            }
                        });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn fixture(d: &Path) -> Result<PathBuf> {
        let src = d.join("Été.flac");
        ensure!(
            Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=duration=1.5",
                    "-metadata",
                    "title=Été"
                ])
                .arg(&src)
                .status()?
                .success(),
            "fixture"
        );
        let song = read(&src)?;
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(32, 32).write_to(&mut png, image::ImageFormat::Png)?;
        apply(
            d,
            &Job {
                tags: song.tags.clone(),
                song,
                dest: src.clone(),
                target: None,
            },
            Some(png.get_ref()),
        )?;
        Ok(src)
    }
    #[test]
    fn presets_and_rejections() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = d.path();
        let src = fixture(root)?;
        let hash = digest(&src)?;
        let stop = AtomicBool::new(false);
        for (i, p) in PRESETS.iter().enumerate() {
            let dest = root.join(format!("test{i}.{}", p.1));
            convert(&src, &dest, p, &stop).with_context(|| p.0)?;
            if p.1 != "wav" {
                assert_eq!(read(&dest)?.tags[1], "Été");
                assert_eq!(artwork(&dest)?, artwork(&src)?);
            }
            if i == 0 {
                let result = Command::new("ffprobe")
                    .args([
                        "-v",
                        "error",
                        "-select_streams",
                        "a:0",
                        "-show_entries",
                        "stream=bit_rate",
                        "-of",
                        "csv=p=0",
                    ])
                    .arg(&dest)
                    .output()?;
                assert_eq!(String::from_utf8(result.stdout)?.trim(), "320000");
            }
            assert!(convert(&src, &dest, p, &stop).is_err());
        }
        let fake = root.join("fake.flac");
        fs::copy(root.join("test0.mp3"), &fake)?;
        let missing = root.join("blocked.flac");
        assert!(convert(&fake, &missing, &PRESETS[5], &stop)
            .unwrap_err()
            .to_string()
            .contains("not an approved"));
        assert!(!missing.exists());
        assert_eq!(hash, digest(&src)?);
        Ok(())
    }
    #[test]
    fn cancel_and_collisions() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = d.path();
        let src = fixture(root)?;
        let dest = root.join("cancel.mp3");
        assert!(convert(&src, &dest, &PRESETS[1], &AtomicBool::new(true)).is_err());
        assert!(!dest.exists());
        let mut song = read(&src)?;
        song.selected = true;
        assert!(plan(root, &[song.clone(), song], "out", &PRESETS[0]).is_err());
        Ok(())
    }
}

#[test]
fn reject_wrong_audio_preset_and_truncation() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let make = |hz| -> Result<PathBuf> {
        let src = root.join(format!("{hz}.flac"));
        ensure!(
            Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    &format!("sine=frequency={hz}:duration=1.5:sample_rate=48000")
                ])
                .arg(&src)
                .status()?
                .success(),
            "fixture"
        );
        Ok(src)
    };
    let a = make(440)?;
    let b = make(880)?;
    let stop = AtomicBool::new(false);
    let dest = root.join("v0.mp3");
    convert(&a, &dest, &PRESETS[1], &stop)?;
    for (src, preset) in [(&b, 1), (&a, 0)] {
        let error = verify(src, &dest, &PRESETS[preset], &probe(src)?).unwrap_err();
        ensure!(error.to_string().contains("fresh encode"), "{error}");
    }
    assert!(verify(&a, &b, &PRESETS[5], &probe(&a)?).is_err());
    let size = dest.metadata()?.len();
    fs::OpenOptions::new()
        .write(true)
        .open(&dest)?
        .set_len(size / 2)?;
    assert!(verify(&a, &dest, &PRESETS[1], &probe(&a)?).is_err());
    Ok(())
}
#[test]
fn failed_publication_removes_only_new_output() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("stage");
    let dest = dir.path().join("dest");
    fs::write(&src, b"invalid")?;
    assert!(publish(&src, &dest, [0; 32]).is_err());
    assert!(!dest.exists());
    fs::write(&dest, b"existing")?;
    assert!(publish(&src, &dest, [0; 32]).is_err());
    assert_eq!(fs::read(dest)?, b"existing");
    Ok(())
}

#[cfg(test)]
mod portable_tests {
    use super::*;
    #[test]
    fn relative_playlist_never_replaces_other_lists() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let job = [(PathBuf::new(), dir.join("Été/song.mp3"))];
        playlist(dir, &job)?;
        playlist(dir, &job)?;
        assert!(playlist(dir, &[]).is_err());
        assert_eq!(
            fs::read_to_string(dir.join("GrooveTag.m3u8"))?,
            "#EXTM3U\n./Été/song.mp3\n"
        );
        Ok(())
    }
    #[test]
    fn portable_reuse_and_gain() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let src = tests::fixture(dir)?;
        let mut song = read(&src)?;
        song.selected = true;
        let plan = layout(dir, &[song], "phone", &PRESETS[1], "Music/%2", true)?;
        let dest = &plan[0].1;
        assert_eq!(dest, &dir.join("phone/Music/Été.mp3"));
        let stop = AtomicBool::new(false);
        convert(&src, dest, &PRESETS[1], &stop)?;
        let hash = digest(dest)?;
        assert!(render(&src, dest, &PRESETS[1], &stop, true)?.contains("Reused"));
        assert!(render(&src, dest, &PRESETS[0], &stop, true).is_err());
        assert_eq!(digest(dest)?, hash);
        let list = gain::analyze(vec![read(&src)?, read(dest)?], true)?;
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].tags[75], list[1].tags[75]);
        for job in list {
            let before = pcm(&job.dest)?;
            apply(dir, &job, None)?;
            assert_eq!(pcm(&job.dest)?, before);
            let saved = read(&job.dest)?;
            for i in 73..77 {
                assert!(!saved.tags[i].is_empty());
                assert_eq!(job.tags[i], saved.tags[i]);
            }
        }
        Ok(())
    }
}

#[test]
fn parallel_verified_outputs_and_templates() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("Album");
    fs::create_dir(&root)?;
    let src = tests::fixture(&root)?;
    let dest = destination(&root, 2, "{folder} [{format}]", 0, "")?;
    assert_eq!(dest, tmp.path().join("Album [MP3 320]"));
    assert!(destination(&root, 2, "../outside", 1, "").is_err());
    assert_eq!(destination(&root, 1, "", 0, "")?, root);
    let stop = AtomicBool::new(false);
    let hash = digest(&src)?;
    let done = parallel(2, 2, &stop, |i| {
        let path = dest.join(format!("{i}.mp3"));
        convert(&src, &path, &PRESETS[i], &stop).unwrap();
        verify(&src, &path, &PRESETS[i], &probe(&src).unwrap()).unwrap();
        true
    });
    assert_eq!(done, 2);
    assert_eq!(hash, digest(&src)?);
    stop.store(true, Ordering::Release);
    assert_eq!(parallel(5, 3, &stop, |_| panic!("cancelled")), 0);
    Ok(())
}

fn run_queue(
    queue: Vec<ExportPlan>,
    workers: usize,
    stop: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    tx: std::sync::mpsc::Sender<String>,
) {
    for ExportPlan {
        extras,
        jobs,
        base,
        preset,
        reuse,
        write_list,
    } in queue
    {
        if stop.load(Ordering::Acquire) {
            break;
        }
        let total = jobs.len();
        let began = std::time::Instant::now();
        let _ = tx.send(format!(
            "{} • {} workers • recheck {} • gain {} • cover limit {} • LRC {}",
            preset.0,
            workers.min(total),
            reuse,
            extras.gain,
            extras.limit,
            extras.lrc
        ));
        let done = parallel(total, workers, &stop, |i| {
            while pause.load(Ordering::Acquire) && !stop.load(Ordering::Acquire) {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            if stop.load(Ordering::Acquire) {
                return false;
            }
            let (src, dest) = &jobs[i];
            let _ = tx.send(format!("{}/{} • {}", i + 1, total, src.display()));
            match render_with(src, dest, preset, &stop, reuse, extras).and_then(|hashes| {
                if extras.lrc {
                    queue::sidecar(src, dest)?;
                }
                Ok(hashes)
            }) {
                Ok(checksums) => {
                    let _ = tx.send(format!(
                        "Verified • {} • {}\n{checksums}",
                        preset.0,
                        dest.display()
                    ));
                    true
                }
                Err(e) => {
                    let _ = tx.send(format!("Skipped {} • {e:#}", src.display()));
                    false
                }
            }
        });
        if write_list && done == total && !stop.load(Ordering::Acquire) {
            let _ = tx.send(match playlist(&base, &jobs) {
                Ok(()) => "Playlist verified • GrooveTag.m3u8".into(),
                Err(e) => {
                    stop.store(true, Ordering::Release);
                    format!("Playlist failed • {e}")
                }
            });
        }
        let _ = tx.send(format!(
            "Finished • {done} of {total} outputs verified in {:.1} s",
            began.elapsed().as_secs_f64()
        ));
        if done != total {
            let _ = tx.send("Queue stopped • review incomplete outputs".into());
            break;
        }
    }
}
#[test]
fn queue_keeps_verified_outputs_on_later_collision() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let src = tests::fixture(tmp.path())?;
    let before = digest(&src)?;
    let mut queue = vec![];
    let mut paths = vec![];
    for i in 0..4 {
        let base = tmp.path().join(i.to_string());
        let dest = base.join("song.mp3");
        paths.push(dest.clone());
        queue.push(ExportPlan {
            extras: Extras::default(),
            jobs: vec![(src.clone(), dest)],
            base,
            preset: &PRESETS[i % 2],
            reuse: false,
            write_list: true,
        });
    }
    fs::create_dir(paths[2].parent().unwrap())?;
    fs::write(&paths[2], b"occupied")?;
    let (tx, rx) = channel();
    run_queue(queue, 2, Arc::default(), Arc::default(), tx);
    assert!(rx.iter().any(|line| line.contains("Queue stopped")));
    for i in 0..2 {
        verify(&src, &paths[i], &PRESETS[i], &probe(&src)?)?;
        assert!(paths[i].with_file_name("GrooveTag.m3u8").is_file());
    }
    assert_eq!(fs::read(&paths[2])?, b"occupied");
    assert!(!paths[3].exists());
    assert_eq!(digest(&src)?, before);
    Ok(())
}
