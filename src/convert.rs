use super::*;
use library::integrity::digest;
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
struct Stream {
    codec: String,
    rate: u64,
    channels: u64,
    art: bool,
}
fn probe(path: &Path) -> Result<Stream> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-show_streams",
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
        codec: a["codec_name"].as_str().unwrap_or_default().into(),
        rate: a["sample_rate"]
            .as_str()
            .context("Missing sample rate")?
            .parse()?,
        channels: a["channels"].as_u64().context("Missing channels")?,
        art: streams.len() > 1,
    })
}
fn ffmpeg(path: &Path) -> Command {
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
    .args(["-map", "0:a:0"]);
    cmd
}
fn pcm(path: &Path) -> Result<(u64, Vec<u8>)> {
    use sha2::{Digest, Sha256};
    let mut child = ffmpeg(path)
        .args(["-c:a", "pcm_s32le", "-f", "s32le", "pipe:1"])
        .stdout(Stdio::piped())
        .spawn()?;
    let mut h = Sha256::new();
    let bytes = std::io::copy(&mut child.stdout.take().unwrap(), &mut h);
    let success = child.wait()?.success();
    let bytes = bytes?;
    ensure!(success && bytes > 0, "Audio decoding failed");
    Ok((bytes, h.finalize().to_vec()))
}
fn convert(src: &Path, dest: &Path, p: &Preset, stop: &AtomicBool) -> Result<()> {
    ensure!(!dest.try_exists()?, "Destination exists");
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
            if matches!(input.rate, 48000 | 96000 | 192000) {
                "48000"
            } else {
                "44100"
            },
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
    let output = probe(&stage)?;
    ensure!(
        output.codec == p.2 && input.channels == output.channels && (!copy_art || output.art),
        "Output stream or artwork mismatch"
    );
    let original = pcm(src)?;
    let encoded = pcm(&stage)?;
    if mp3 {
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
    ensure!(digest(src)? == before, "Source changed");
    let hash = library::integrity::synced(&stage)?;
    ensure!(!stop.load(Ordering::Acquire), "Cancelled");
    fs::hard_link(&stage, dest).context("Cannot publish output without overwriting")?;
    fs::File::open(dir)?.sync_all()?;
    ensure!(digest(dest)? == hash, "Installed copy checksum mismatch");
    Ok(())
}
#[derive(Default)]
pub struct Converter {
    pub open: bool,
    format: usize,
    path: String,
    pending: Option<Receiver<String>>,
    stop: Arc<AtomicBool>,
    log: Vec<String>,
}
fn plan(root: &Path, files: &[Song], path: &str, p: &Preset) -> Result<Vec<(PathBuf, PathBuf)>> {
    let base = root.join(path);
    ensure!(!path.trim().is_empty(), "Choose an output folder");
    let mut seen = std::collections::HashSet::new();
    let mut jobs = vec![];
    for s in files.iter().filter(|s| s.selected) {
        let dest = base.join(s.path.strip_prefix(root)?).with_extension(p.1);
        ensure!(
            seen.insert(dest.clone()) && !dest.try_exists()?,
            "Output conflict • {}",
            dest.display()
        );
        jobs.push((s.path.clone(), dest));
    }
    ensure!(!jobs.is_empty(), "Check one or more tracks first");
    Ok(jobs)
}
impl App {
    pub fn conversion_dialog(&mut self, ctx: &eg::Context) {
        let c = &mut self.converter;
        if !c.open {
            return;
        }
        if let Some(rx) = &c.pending {
            ctx.request_repaint_after(std::time::Duration::from_millis(160));
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                c.stop.store(true, Ordering::Release);
            }
            loop {
                match rx.try_recv() {
                    Ok(line) => c.log.push(line),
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
        dialog(ctx, "convert", "Convert lossless files".into(), |ui| {
            ui.set_width(760.);
            ui.label("Checked FLAC, ALAC, APE or integer PCM tracks • Originals stay in place");
            let busy = c.pending.is_some();
            ui.add_enabled_ui(!busy, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Output format");
                    ComboBox::from_id_salt("preset")
                        .selected_text(PRESETS[c.format].0)
                        .show_ui(ui, |ui| {
                            for (i, p) in PRESETS.iter().enumerate() {
                                ui.selectable_value(&mut c.format, i, p.0);
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label("Output folder");
                    ui.add(TextEdit::singleline(&mut c.path).desired_width(570.));
                });
            });
            let preset = &PRESETS[c.format];
            ui.label(if preset.1=="mp3"{"Lossy • Mono or stereo, 44.1 or 48 kHz. Compatible tags and first embedded image copied."}else{"Decoded samples must match exactly. Tags depend on format. WAV omits artwork."});
            ui.label("Subfolders are preserved. Existing files are never overwritten.");
            if !busy && c.log.is_empty() {
                match plan(&self.root, &self.songs, &c.path, preset) {
                    Ok(jobs) => {
                        ScrollArea::vertical()
                            .id_salt("destinations")
                            .max_height(125.)
                            .show(ui, |ui| {
                                for (a, b) in &jobs {
                                    ui.label(format!(
                                        "{} → {}",
                                        a.file_name().unwrap_or_default().to_string_lossy(),
                                        b.display()
                                    ));
                                }
                            });
                        if ui
                            .button(format!(
                                "Convert {} checked file{}",
                                jobs.len(),
                                if jobs.len() == 1 { "" } else { "s" }
                            ))
                            .clicked()
                        {
                            c.log.clear();
                            let (tx, rx) = channel();
                            c.pending = Some(rx);
                            c.stop = Arc::default();
                            let stop = c.stop.clone();
                            std::thread::spawn(move || {
                                let mut done = 0;
                                let total = jobs.len();
                                for (i, (src, dest)) in jobs.into_iter().enumerate() {
                                    if stop.load(Ordering::Acquire) {
                                        break;
                                    }
                                    let _ =
                                        tx.send(format!("{}/{} • {}", i + 1, total, src.display()));
                                    match convert(&src, &dest, preset, &stop) {
                                        Ok(()) => {
                                            done += 1;
                                            let _ = tx.send(format!("Verified {}", dest.display()));
                                        }
                                        Err(e) => {
                                            let _ = tx.send(format!("Skipped • {e:#}"));
                                        }
                                    }
                                }
                                let _ = tx
                                    .send(format!("Finished • {done} of {total} outputs verified"));
                            });
                        }
                    }
                    Err(e) => {
                        ui.label(e.to_string());
                    }
                }
            }
            if c.pending.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    if ui.button("Cancel after current verification").clicked() {
                        c.stop.store(true, Ordering::Release);
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    if !c.log.is_empty() && ui.button("New conversion").clicked() {
                        c.log.clear();
                    }
                    if ui.button("Close").clicked() {
                        c.open = false;
                        c.log.clear();
                    }
                });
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
    fn fixture(d: &Path) -> Result<PathBuf> {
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
