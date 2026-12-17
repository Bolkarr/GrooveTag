use super::*;
use rustix::fs::{renameat_with, RenameFlags, CWD};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};

fn parse(text: &str, name: &str, rate: u64, total: u64) -> Result<Vec<(u64, String)>> {
    let mut file = false;
    let mut list = vec![];
    let mut title = None;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        let mut words = line.split_whitespace();
        match words.next().unwrap_or("") {
            "FILE" => {
                ensure!(
                    !file
                        && line
                            .strip_prefix("FILE")
                            .unwrap()
                            .trim()
                            .strip_suffix(" WAVE")
                            .is_some_and(|s| s.trim_matches('"') == name),
                    "Expected one FILE matching selected FLAC"
                );
                file = true;
            }
            "TRACK" => {
                ensure!(
                    file && title.is_none()
                        && words.next().context("Track number")?.parse::<usize>()?
                            == list.len() + 1
                        && words.next() == Some("AUDIO")
                        && list.len() < 99,
                    "Expected consecutive audio tracks"
                );
                title = Some(format!("Track {:02}", list.len() + 1));
            }
            "TITLE" if title.is_some() => {
                title = Some(line[5..].trim().trim_matches('"').to_string())
            }
            "INDEX" => {
                ensure!(
                    words.next() == Some("01"),
                    "Only INDEX 01 supported • pregaps require manual review"
                );
                let t = words
                    .next()
                    .context("Missing time")?
                    .split(':')
                    .map(str::parse::<u32>)
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                ensure!(
                    t.len() == 3
                        && t[0] < 10000
                        && t[1] < 60
                        && t[2] < 75
                        && words.next().is_none(),
                    "Invalid CUE time"
                );
                let ticks = (u64::from(t[0]) * 60 + u64::from(t[1])) * 75 + u64::from(t[2]);
                let pos = ticks.checked_mul(rate).context("CUE position overflow")?;
                ensure!(
                    pos % 75 == 0
                        && pos / 75 < total
                        && list.last().map_or(pos == 0, |(s, _)| *s < pos / 75),
                    "Invalid or fractional CUE boundary"
                );
                list.push((
                    pos / 75,
                    title.take().context("Expected TRACK before INDEX")?,
                ));
            }
            "REM" | "PERFORMER" | "TITLE" | "CATALOG" | "ISRC" | "" => {}
            _ => anyhow::bail!("Unsupported CUE directive • {line}"),
        }
    }
    ensure!(
        title.is_none() && list.len() >= 2,
        "Need at least two complete tracks"
    );
    Ok(list)
}
pub(super) fn split(
    src: &Path,
    stop: &AtomicBool,
    pause: &AtomicBool,
    tx: &std::sync::mpsc::Sender<String>,
) -> Result<()> {
    let cue = src.with_extension("cue");
    let version = stamp(src)?;
    let cue_stamp = stamp(&cue)?;
    ensure!(cue_stamp[1] <= 1024 * 1024, "CUE too large");
    let info = probe(src)?;
    let total = info
        .declared_samples
        .context("Need FLAC with declared samples")?;
    ensure!(
        info.codec == "flac" && (1..=2).contains(&info.channels) && info.rate > 0,
        "Expected mono or stereo FLAC"
    );
    let list = parse(
        &fs::read_to_string(&cue)?,
        src.file_name()
            .and_then(|s| s.to_str())
            .context("UTF-8 required")?,
        info.rate,
        total,
    )?;
    let dest = src.with_extension("tracks");
    ensure!(!dest.try_exists()?, "Track folder already exists");
    let parent = src.parent().context("Missing folder")?;
    let tmp = tempfile::tempdir_in(parent)?;
    let folder = tmp.path().join("tracks");
    fs::create_dir(&folder)?;
    let errors = tempfile::tempfile()?;
    let mut child = ffmpeg(src)
        .args(["-c:a", "pcm_s32le", "-f", "s32le", "pipe:1"])
        .stderr(errors.try_clone()?)
        .stdout(Stdio::piped())
        .spawn()?;
    let result = (|| -> Result<()> {
        let mut stream = child.stdout.take().unwrap();
        let mut buf = vec![0; 131072];
        for (i, (start, title)) in list.iter().enumerate() {
            while pause.load(Ordering::Acquire) && !stop.load(Ordering::Acquire) {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            ensure!(!stop.load(Ordering::Acquire), "Cancelled");
            let end = list.get(i + 1).map_or(total, |x| x.0);
            let bytes = (end - start)
                .checked_mul(info.channels * 4)
                .context("Invalid sample count")?;
            let raw = tmp.path().join("track.raw");
            let mut f = fs::File::create(&raw)?;
            let mut hash = Sha256::new();
            let mut left = bytes;
            while left > 0 {
                ensure!(!stop.load(Ordering::Acquire), "Cancelled");
                let n = left.min(buf.len() as u64) as usize;
                stream.read_exact(&mut buf[..n])?;
                hash.update(&buf[..n]);
                f.write_all(&buf[..n])?;
                left -= n as u64;
            }
            drop(f);
            let out = folder.join(format!("{:02}.flac", i + 1));
            let mut cmd = Command::new("ffmpeg");
            cmd.args([
                "-nostdin",
                "-v",
                "error",
                "-xerror",
                "-f",
                "s32le",
                "-ar",
                &info.rate.to_string(),
                "-ac",
                &info.channels.to_string(),
                "-i",
            ])
            .arg(&raw)
            .args([
                "-c:a",
                "flac",
                "-threads",
                "1",
                "-metadata",
                &format!("title={title}"),
                "-metadata",
                &format!("track={}", i + 1),
            ]);
            for key in ["artist", "album", "date", "genre"] {
                if let Some(v) = field(&info.tags, key) {
                    cmd.args(["-metadata", &format!("{key}={v}")]);
                }
            }
            let encoded = cmd.arg("-n").arg(&out).output()?;
            ensure!(
                encoded.status.success() && encoded.stderr.is_empty(),
                "CUE encoding failed"
            );
            let check = probe(&out)?;
            ensure!(
                check.rate == info.rate
                    && check.channels == info.channels
                    && check.declared_samples == Some(end - start)
                    && pcm(&out)? == (bytes, hash.finalize().to_vec()),
                "Segment sample verification failed"
            );
            fs::File::open(&out)?.sync_all()?;
            let _ = tx.send(format!(
                "Checked segment {} of {} • samples {start}..{end}",
                i + 1,
                list.len()
            ));
        }
        ensure!(
            stream.read(&mut buf)? == 0,
            "Trailing audio beyond declared samples"
        );
        Ok(())
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    result?;
    ensure!(
        status.success()
            && errors.metadata()?.len() == 0
            && stamp(src)? == version
            && stamp(&cue)? == cue_stamp,
        "Decode failed or inputs changed"
    );
    ensure!(!stop.load(Ordering::Acquire), "Cancelled");
    fs::File::open(&folder)?.sync_all()?;
    renameat_with(CWD, &folder, CWD, &dest, RenameFlags::NOREPLACE)?;
    fs::File::open(parent)?.sync_all()?;
    let _ = tx.send(format!(
        "Verified • {} tracks • {}",
        list.len(),
        dest.display()
    ));
    Ok(())
}
#[test]
fn boundaries() -> Result<()> {
    let d = tempfile::tempdir()?;
    let src = tests::fixture(d.path())?;
    let text="FILE \"Été.flac\" WAVE\nTRACK 01 AUDIO\nTITLE \"First\"\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nINDEX 01 00:00:37";
    assert!(parse(
        &text.replace("00:00:37", "00:00:00"),
        "Été.flac",
        44100,
        66150
    )
    .is_err());
    assert!(parse(
        &text.replace("INDEX 01", "INDEX 00"),
        "Été.flac",
        44100,
        66150
    )
    .is_err());
    fs::write(src.with_extension("cue"), text)?;
    let (tx, _rx) = channel();
    let flag = AtomicBool::default();
    split(&src, &flag, &flag, &tx)?;
    let folder = src.with_extension("tracks");
    assert_eq!(
        probe(&folder.join("01.flac"))?.declared_samples,
        Some(37 * 588)
    );
    assert_eq!(
        probe(&folder.join("02.flac"))?.declared_samples,
        Some(66150 - 37 * 588)
    );
    assert!(split(&src, &flag, &flag, &tx).is_err());
    Ok(())
}
