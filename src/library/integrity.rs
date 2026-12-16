use super::*;
use rustix::fs::{renameat_with, RenameFlags, CWD};
use sha2::{Digest, Sha256};
use std::process::Command;

pub type Hash = [u8; 32];
pub fn digest(path: &Path) -> Result<Hash> {
    let mut h = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut h)?;
    Ok(h.finalize().into())
}
pub fn synced(path: &Path) -> Result<Hash> {
    fs::File::open(path)?.sync_all()?;
    digest(path)
}

fn run(tool: &str, args: &[&str], p: &Path, output: &[&str]) -> Result<String> {
    let result = Command::new(tool)
        .args(["-v", "error", "-protocol_whitelist", "file"])
        .args(args)
        .arg("-i")
        .arg(p)
        .args(output)
        .output()
        .with_context(|| {
            format!("Audio verification requires {tool}. Install the FFmpeg package")
        })?;
    ensure!(
        result.status.success() && result.stderr.is_empty(),
        "{tool} could not verify {} • {}",
        p.display(),
        String::from_utf8_lossy(&result.stderr)
            .chars()
            .take(300)
            .collect::<String>()
    );
    Ok(String::from_utf8(result.stdout)?)
}
#[derive(PartialEq, Debug)]
struct Audio {
    properties: String,
    streams: Vec<String>,
}
fn audio(p: &Path) -> Result<Audio> {
    const STREAM_FIELDS: &str =
        "stream=codec_name,sample_rate,channels,channel_layout,bits_per_sample,bits_per_raw_sample";
    let properties = run(
        "ffprobe",
        &[
            "-select_streams",
            "a",
            "-show_entries",
            STREAM_FIELDS,
            "-of",
            "json",
        ],
        p,
        &[],
    )?;
    // Side data such as ReplayGain has different output layouts across FFprobe versions.
    // Compare the selected audio properties in stream order, independently of side data.
    let json: serde_json::Value = serde_json::from_str(&properties)?;
    let audio_streams = json["streams"]
        .as_array()
        .context("Missing audio streams")?;
    let count = audio_streams.len();
    let keys = STREAM_FIELDS.strip_prefix("stream=").unwrap();
    let mut values = Vec::new();
    for stream in audio_streams {
        ensure!(
            stream["codec_name"].is_string()
                && stream["sample_rate"].is_string()
                && stream["channels"].is_number(),
            "Incomplete audio properties"
        );
        values.push(keys.split(',').map(|key| &stream[key]).collect::<Vec<_>>());
    }
    let properties = serde_json::to_string(&values)?;
    ensure!(count > 0, "No audio stream");
    // Hash the original compressed packets as well as a full lossless PCM decode.
    // Audio-only maps exclude attached images. Keep stream indexes in both sets.
    let output = run(
        "ffmpeg",
        &[
            "-nostdin",
            "-xerror",
            "-err_detect",
            "explode",
            "-threads",
            "1",
        ],
        p,
        &[
            "-map",
            "0:a",
            "-c:a",
            "copy",
            "-f",
            "streamhash",
            "-hash",
            "sha256",
            "pipe:1",
            "-map",
            "0:a",
            "-c:a",
            "pcm_f64le",
            "-f",
            "streamhash",
            "-hash",
            "sha256",
            "pipe:1",
        ],
    )?;
    let mut streams: Vec<_> = output.lines().map(str::to_owned).collect();
    streams.sort();
    ensure!(streams.len() == 2 * count, "Incomplete audio verification");
    for i in 0..count {
        let prefix = format!("{i},a,SHA256=");
        ensure!(
            streams
                .iter()
                .filter_map(|s| s.strip_prefix(&prefix))
                .filter(|h| h.len() == 64
                    && h.bytes().all(|c| c.is_ascii_hexdigit())
                    && *h != "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
                .count()
                == 2,
            "Empty or unreadable audio stream {i}"
        );
    }
    Ok(Audio {
        properties,
        streams,
    })
}
pub fn verify_audio(original: &Path, edited: &Path) -> Result<()> {
    ensure!(
        audio(original)? == audio(edited)?,
        "Audio integrity mismatch • Original retained"
    );
    Ok(())
}
fn exchange(a: &Path, b: &Path) -> Result<()> {
    renameat_with(CWD, a, CWD, b, RenameFlags::EXCHANGE)
        .context("Filesystem must support atomic exchange")?;
    Ok(())
}
// Filesystems without RENAME_EXCHANGE can still support a single replacing
// rename. Prepare and verify a private rollback copy before touching the path.
fn replace_with_rollback(stage: &Path, dest: &Path, expected: Hash) -> Result<()> {
    let dir = dest.parent().context("No parent")?;
    let folder = fs::File::open(dir)?;
    folder
        .sync_all()
        .context("Filesystem cannot sync the destination folder")?;
    let original_stamp = stamp(dest)?;
    let rollback = tempfile::NamedTempFile::new_in(dir)?;
    fs::copy(dest, rollback.path())?;
    let before = synced(rollback.path())?;
    ensure!(
        digest(stage)? == expected && digest(dest)? == before && stamp(dest)? == original_stamp,
        "File changed before replacement"
    );
    fs::rename(stage, dest).context("Filesystem cannot replace the original")?;
    let verify = (|| -> Result<()> {
        folder.sync_all()?;
        ensure!(digest(dest)? == expected, "Installed checksum mismatch");
        Ok(())
    })();
    if let Err(e) = verify {
        if let Err(failure) = fs::rename(rollback.path(), dest) {
            let path = rollback.into_temp_path().keep()?;
            bail!(
                "Rollback failed ({failure}). Recover the original from {}",
                path.display()
            );
        }
        folder.sync_all()?;
        ensure!(
            digest(dest)? == before,
            "Rollback failed verification. Recover from .groovetag-backups"
        );
        return Err(e.context("Original restored"));
    }
    Ok(())
}
pub fn install(stage: &Path, src: &Path, dest: &Path, expected: Hash) -> Result<()> {
    let inplace = src == dest;
    if inplace {
        match renameat_with(CWD, stage, CWD, dest, RenameFlags::EXCHANGE) {
            Ok(()) => {}
            Err(
                rustix::io::Errno::INVAL | rustix::io::Errno::NOSYS | rustix::io::Errno::OPNOTSUPP,
            ) => return replace_with_rollback(stage, dest, expected),
            Err(e) => return Err(e).context("Could not exchange original and verified copy"),
        }
    } else {
        fs::hard_link(stage, dest)?;
    }
    let check = (|| -> Result<()> {
        fs::File::open(dest.parent().context("Missing destination directory")?)?.sync_all()?;
        ensure!(
            digest(dest)? == expected,
            "Installed file failed SHA-256 verification"
        );
        Ok(())
    })();
    if let Err(e) = check {
        if inplace {
            exchange(stage, dest).context("Rollback failed. Recover from .groovetag-backups")?;
        } else {
            fs::remove_file(dest)?;
        }
        return Err(e.context("Install verification failed • original retained"));
    }
    if !inplace {
        fs::remove_file(stage)?;
        fs::remove_file(src)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn different_samples_or_invalid_streams_fail() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let a = dir.path().join("a.flac");
        let b = dir.path().join("b.flac");
        for (file, hz) in [(&a, 440), (&b, 880)] {
            ensure!(
                Command::new("ffmpeg")
                    .args([
                        "-loglevel",
                        "error",
                        "-f",
                        "lavfi",
                        "-i",
                        &format!("sine=frequency={hz}:duration=0.25")
                    ])
                    .arg(file)
                    .status()?
                    .success(),
                "Could not generate fixture"
            );
        }
        let original = digest(&a)?;
        assert!(verify_audio(&a, &b)
            .unwrap_err()
            .to_string()
            .contains("mismatch"));
        fs::write(&b, b"not audio")?;
        assert!(verify_audio(&a, &b).is_err());
        assert_eq!(digest(&a)?, original);
        Ok(())
    }
    #[test]
    fn damaged_install_restores_original() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let src = dir.path().join("source");
        let stage = dir.path().join("stage");
        let dest = dir.path().join("destination");
        fs::write(&src, b"original")?;
        fs::write(&stage, b"valid edit")?;
        let expected = digest(&stage)?;
        fs::write(&stage, b"corrupted")?;
        assert!(install(&stage, &src, &src, expected).is_err());
        assert_eq!(fs::read(&src)?, b"original");
        assert!(install(&stage, &src, &dest, expected).is_err());
        assert_eq!(fs::read(&src)?, b"original");
        assert!(!dest.exists());
        Ok(())
    }
}

#[test]
fn portable_replace_requires_verified_bytes() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dest = tmp.path().join("music.flac");
    let stage = tmp.path().join("stage");
    fs::write(&dest, b"original")?;
    fs::write(&stage, b"verified")?;
    assert!(replace_with_rollback(&stage, &dest, [0; 32]).is_err());
    assert_eq!(fs::read(&dest)?, b"original");
    replace_with_rollback(&stage, &dest, digest(&stage)?)?;
    assert_eq!(fs::read(&dest)?, b"verified");
    Ok(())
}
