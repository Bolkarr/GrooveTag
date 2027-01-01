pub(crate) mod integrity;
mod space;
use anyhow::{bail, ensure, Context, Result};
use lofty::tag::TagType;
use lofty::{
    config::WriteOptions,
    picture::{Picture, PictureType},
    prelude::*,
    tag::Tag,
};
use regex::Regex;
pub use space::{preflight, preflight_workers};
use std::{
    collections::HashSet,
    fs,
    io::Cursor,
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
};
use ItemKey::*;

pub mod cache;
mod metadata;
pub use metadata::*;
#[derive(Clone, Debug)]
pub struct Song {
    pub(crate) search: Option<std::sync::Arc<str>>,
    cached: bool,
    pub path: PathBuf,
    pub tags: Fields,
    pub selected: bool,
    pub art: bool,
    pub bytes: u64,
    pub bitrate: u32,
    pub secs: u64,
    pub(crate) version: [u64; 4],
}
pub struct Job {
    pub target: Option<id3::Version>,
    pub song: Song,
    pub dest: PathBuf,
    pub tags: Fields,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Undo {
    #[serde(default)]
    modified: Option<std::time::SystemTime>,
    #[serde(default)]
    sidecar: Option<integrity::Hash>,
    backup_stamp: [u64; 4],
    #[serde(default)]
    original_hash: Option<integrity::Hash>,
    original: PathBuf,
    backup: PathBuf,
    dest: PathBuf,
    version: [u64; 4],
}

pub(crate) fn stamp(p: &Path) -> Result<[u64; 4]> {
    file_stamp(&p.symlink_metadata()?)
}
fn file_stamp(m: &fs::Metadata) -> Result<[u64; 4]> {
    ensure!(m.is_file() && m.nlink() == 1, "Linked files are skipped");
    Ok([m.ino(), m.len(), m.ctime() as _, m.ctime_nsec() as _])
}
use lofty::ape::ApeTag;
const FRONT: &str = "Cover Art (Front)";
fn ape_art(tag: &Tag) -> Option<Vec<u8>> {
    if tag.tag_type() != TagType::Ape {
        return None;
    }
    let native = ApeTag::from(tag.clone());
    let bytes = native.get(FRONT)?.value().binary()?;
    Some(Picture::from_ape_bytes(FRONT, bytes).ok()?.data().to_vec())
}
fn front(tag: &Tag) -> Option<&Picture> {
    tag.get_picture_type(PictureType::CoverFront)
        .or_else(|| tag.pictures().first())
}
pub fn artwork(p: &Path) -> Result<Vec<u8>> {
    let f = lofty::read_from_path(p)?;
    if let Some(bytes) = f.primary_tag().and_then(ape_art) {
        return Ok(bytes);
    }
    Ok(f.primary_tag()
        .or_else(|| f.first_tag())
        .and_then(front)
        .context("No embedded cover")?
        .data()
        .to_vec())
}
pub fn read(p: &Path) -> Result<Song> {
    let version = stamp(p)?;
    let f = lofty::read_from_path(p)?;
    let tag = f.primary_tag().or_else(|| f.first_tag());
    let tags = read_fields(p, tag)?;
    Ok(Song {
        search: None,
        cached: false,
        path: p.into(),
        tags,
        selected: false,
        art: tag.and_then(front).is_some() || tag.and_then(ape_art).is_some(),
        bytes: version[1],
        bitrate: f.properties().audio_bitrate().unwrap_or_default(),
        secs: f.properties().duration().as_secs(),
        version,
    })
}
pub fn music_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase()
            .as_str(),
        "mp3"
            | "flac"
            | "ogg"
            | "oga"
            | "opus"
            | "spx"
            | "m4a"
            | "mp4"
            | "m4b"
            | "wav"
            | "aif"
            | "aiff"
            | "aac"
            | "wv"
            | "ape"
            | "mpc"
            | "mp+"
    )
}
pub fn scan(
    root: &Path,
    recursive: bool,
    songs: &mut Vec<Song>,
    skipped: &mut usize,
    progress: &impl Fn(usize, usize) -> bool,
) -> Result<()> {
    let count = std::cell::Cell::new(songs.len());
    walk(
        root,
        recursive,
        skipped,
        &|n| progress(count.get(), n),
        &mut |path| {
            songs.push(read(&path)?);
            count.set(songs.len());
            Ok(())
        },
    )
}
fn walk(
    root: &Path,
    recursive: bool,
    skipped: &mut usize,
    active: &impl Fn(usize) -> bool,
    visit: &mut impl FnMut(PathBuf) -> Result<()>,
) -> Result<()> {
    for entry in root.read_dir()? {
        ensure!(active(*skipped), "Scan cancelled");
        let Ok(e) = entry else {
            *skipped += 1;
            continue;
        };
        let Ok(kind) = e.file_type() else {
            *skipped += 1;
            continue;
        };
        if kind.is_dir() && recursive && !e.file_name().to_string_lossy().starts_with('.') {
            if walk(&e.path(), true, skipped, active, visit).is_err() {
                ensure!(active(*skipped), "Scan cancelled");
                *skipped += 1;
            }
        } else if kind.is_file() && music_path(&e.path()) && visit(e.path()).is_err() {
            *skipped += 1;
        }
    }
    Ok(())
}
impl Song {
    #[cfg(test)]
    pub fn was_cached(&self) -> bool {
        self.cached
    }
    pub fn index_search(&mut self) {
        let path = self.path.to_string_lossy();
        if path.len() + self.tags[..10].iter().map(String::len).sum::<usize>() > 4096 {
            return;
        }
        let mut key = path.to_lowercase();
        for v in &self.tags[..10] {
            if !v.is_empty() {
                key.push('\0');
                key.push_str(&v.to_lowercase());
            }
        }
        self.search = Some(key.into());
    }
}
pub fn mask(
    song: &Song,
    pattern: &str,
    fields: &mut Fields,
    import: bool,
    index: usize,
) -> Result<PathBuf> {
    let pattern = pattern.replace('\\', "/");
    let re = Regex::new(r"%(?:aa|co|cp|[0-9#btdf]|[A-Za-z]+)|\{[^}]+\}")?;
    let mut keys = vec![];
    let mut output = String::new();
    let mut last = 0;
    for token in re.find_iter(&pattern) {
        let literal = &pattern[last..token.start()];
        if import {
            output += &regex::escape(literal)
        } else {
            output += literal
        }
        last = token.end();
        let token_text = token.as_str().trim_matches(['{', '}']);
        let (name, fallback) = token_text
            .split_once('|')
            .map_or((token_text, None), |(n, v)| (n, Some(v)));
        ensure!(
            !import || fallback.is_none(),
            "Fallbacks are for renaming only"
        );
        let key = match name {
            "%f" => 108,
            "%1" => 0,
            "%2" => 1,
            "%3" => 2,
            "%4" => 3,
            "%5" => 4,
            "%6" => 5,
            "%#" => 6,
            "%aa" => 7,
            "%9" => 9,
            "%b" => 11,
            "%0" => 104,
            "%t" => 105,
            "%co" => 12,
            "%cp" => 8,
            "%d" if import => 107,
            "%d" => bail!("%d is for importing filenames"),
            "%7" => 106,
            "%8" => 103,
            s => LABEL
                .iter()
                .position(|name| name.to_lowercase().replace(' ', "") == s)
                .with_context(|| format!("Unknown mask field {}", token.as_str()))?,
        };
        if import {
            ensure!(
                key >= LABEL.len() || !keys.contains(&key),
                "Repeated import field"
            );
            output += if key == 5 || key == 6 {
                r"([0-9]+)"
            } else {
                r"([^/]+?)"
            };
        } else {
            let value = match key {
                108 => song
                    .path
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                i if i < LABEL.len() && fields[i].is_empty() => fallback
                    .with_context(|| format!("Missing {}", LABEL[i]))?
                    .to_owned(),
                104 => song.bitrate.to_string(),
                105 => format!("{}-{:02}", song.secs / 60, song.secs % 60),
                106 => song
                    .path
                    .file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                103 => format!("{index:02}"),
                5 | 6 => format!("{:0>2}", fields[key].split('/').next().unwrap_or("")),
                _ => fields[key].clone(),
            };
            output += &value.replace(['/', '\\', '\n', '\r'], "_");
        }
        keys.push(key);
    }
    ensure!(!keys.is_empty(), "Add a mask field");
    if import {
        output += &regex::escape(&pattern[last..]);
        let mut source = song.path.clone();
        source.set_extension("");
        let path = source.to_string_lossy();
        let regex = Regex::new(&format!("(?:^|/){output}$"))?;
        let groups = regex.captures(&path).context("Path does not match mask")?;
        for (n, key) in keys.into_iter().enumerate() {
            if key < LABEL.len() {
                fields[key] = groups[n + 1].to_owned()
            }
        }
        Ok(song.path.clone())
    } else {
        output += &pattern[last..];
        ensure!(
            !output
                .split('/')
                .any(|s| s.trim().is_empty() || s.starts_with('.') || s.contains('\0')),
            "Invalid name or folder"
        );
        Ok(PathBuf::from(format!(
            "{}.{}",
            output,
            song.path.extension().unwrap().to_string_lossy()
        )))
    }
}

pub fn lrc_move(j: &Job) -> Result<Option<(PathBuf, PathBuf)>> {
    if j.song.path == j.dest {
        return Ok(None);
    }
    let from = j.song.path.with_extension("lrc");
    let to = j.dest.with_extension("lrc");
    if from == to {
        return Ok(None);
    }
    ensure!(
        !to.try_exists()?,
        "Lyrics already exist at {}",
        to.display()
    );
    if !from.try_exists()? {
        return Ok(None);
    }
    stamp(&from)?;
    for file in from.parent().context("Missing lyrics folder")?.read_dir()? {
        let p = file?.path();
        ensure!(
            p == j.song.path || !music_path(&p) || p.file_stem() != from.file_stem(),
            "Multiple tracks share {}",
            from.display()
        );
    }
    Ok(Some((from, to)))
}
fn with_lrc(
    from: &Path,
    to: &Path,
    expected: integrity::Hash,
    install: impl FnOnce() -> Result<()>,
) -> Result<()> {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    stamp(from)?;
    ensure!(
        integrity::digest(from)? == expected,
        "Lyrics changed since saving"
    );
    renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE)
        .context("Could not move timed lyrics")?;
    if let Err(e) = (|| {
        ensure!(
            integrity::digest(to)? == expected,
            "Lyrics checksum mismatch"
        );
        install()
    })() {
        renameat_with(CWD, to, CWD, from, RenameFlags::NOREPLACE).with_context(|| {
            format!(
                "Could not roll back lyrics. Recover {} manually. {e}",
                to.display()
            )
        })?;
        return Err(e);
    }
    Ok(())
}
pub fn validate(root: &Path, jobs: &[Job]) -> Result<()> {
    let mut seen = HashSet::new();
    ensure!(!jobs.is_empty(), "Select files and make a change first");
    let mut timed = HashSet::new();
    let mut stems = std::collections::HashMap::new();
    for job in jobs {
        *stems
            .entry(job.dest.with_extension("lrc"))
            .or_insert(0usize) += 1;
        if let Some((_, dest)) = lrc_move(job)? {
            ensure!(timed.insert(dest), "Duplicate lyrics destination");
        }
        let d = &job.dest;
        ensure!(
            stamp(&job.song.path)? == job.song.version,
            "Source changed. Refresh the folder"
        );
        ensure!(
            seen.insert(d) && (d == &job.song.path || d.symlink_metadata().is_err()),
            "Name conflict: {}",
            d.display()
        );
        let mut dir = root.to_owned();
        for c in d.parent().unwrap().strip_prefix(root)?.components() {
            ensure!(matches!(c, Component::Normal(_)), "Unsafe folder");
            dir.push(c);
            if let Ok(m) = dir.symlink_metadata() {
                ensure!(m.is_dir(), "Invalid folder: {}", dir.display())
            }
        }
    }
    ensure!(
        timed.iter().all(|p| stems.get(p) == Some(&1)),
        "Multiple output tracks would share timed lyrics"
    );
    Ok(())
}
#[cfg(test)]
pub fn apply(root: &Path, j: &Job, cover: Option<&[u8]>) -> Result<Undo> {
    apply_inner(root, j, cover, None, false, None, |_| {})
}
pub fn apply_progress(
    root: &Path,
    j: &Job,
    cover: Option<&[u8]>,
    preserve: bool,
    pending: Option<&crate::recovery::Pending>,
    step: impl Fn(u8),
) -> Result<Undo> {
    apply_inner(root, j, cover, None, preserve, pending, step)
}
#[cfg(test)]
pub fn embed_timed(root: &Path, song: &Song, cues: &[(i64, String)]) -> Result<Undo> {
    save_timing(root, song, cues, false)
}
pub fn save_timing(
    root: &Path,
    song: &Song,
    cues: &[(i64, String)],
    preserve: bool,
) -> Result<Undo> {
    ensure!(
        mp3(&song.path) && !cues.is_empty(),
        "Choose an MP3 and load timed lyrics first"
    );
    ensure!(
        cues.windows(2).all(|w| w[0].0 <= w[1].0),
        "Check timestamp order"
    );
    let content = cues
        .iter()
        .map(|(ms, line)| {
            ensure!(!line.contains('\0'), "Invalid lyric text");
            Ok((
                u32::try_from(*ms).context("Timestamp outside ID3 range")?,
                line.clone(),
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let job = Job {
        song: song.clone(),
        dest: song.path.clone(),
        tags: song.tags.clone(),
        target: None,
    };
    validate(root, std::slice::from_ref(&job))?;
    preflight(root, std::slice::from_ref(&job), None)?;
    let journal = crate::archive::journal(root, std::slice::from_ref(&job), true)?;
    let pending = crate::recovery::Pending::begin(&journal)?;
    let undo = apply_inner(
        root,
        &job,
        None,
        Some(&content),
        preserve,
        Some(&pending),
        |_| {},
    )?;
    pending.finish()?;
    Ok(undo)
}
// Some mounts finalize metadata after close. Only accept a new stamp after
// a stable reread matching the original bytes. Source and cleanup guards stay strict.
fn verified_backup_stamp(
    path: &Path,
    expected: [u64; 4],
    original: integrity::Hash,
) -> Result<[u64; 4]> {
    let observed = stamp(path)?;
    if observed == expected {
        return Ok(expected);
    }
    ensure!(
        observed[1] == expected[1] && integrity::digest(path)? == original,
        "Backup contents changed. Original left untouched. Check storage or sync activity."
    );
    ensure!(
        stamp(path)? == observed,
        "Backup is still changing. Wait for storage or sync activity to settle and retry."
    );
    Ok(observed)
}
fn apply_inner(
    root: &Path,
    j: &Job,
    cover: Option<&[u8]>,
    timed: Option<&[(u32, String)]>,
    preserve: bool,
    pending: Option<&crate::recovery::Pending>,
    step: impl Fn(u8),
) -> Result<Undo> {
    step(1);
    preflight(root, std::slice::from_ref(j), cover)?;
    validate(root, std::slice::from_ref(j))?;
    let src = &j.song.path;
    let modified = if preserve {
        Some(src.metadata()?.modified()?)
    } else {
        None
    };
    let dir = root.join(".groovetag-backups");
    if !dir.exists() {
        fs::create_dir(&dir)?
    }
    ensure!(dir.symlink_metadata()?.is_dir(), "Invalid backup folder");
    let backup = tempfile::tempdir_in(&dir)?
        .keep()
        .join(src.strip_prefix(root)?);
    fs::create_dir_all(backup.parent().unwrap())?;
    fs::copy(src, &backup)?;
    let original = integrity::synced(&backup)?;
    ensure!(
        integrity::digest(src)? == original,
        "Backup verification failed"
    );
    if j.song.cached {
        let fresh = read(&backup)?;
        ensure!(fresh.tags==j.song.tags && fresh.art==j.song.art && fresh.secs==j.song.secs && fresh.bitrate==j.song.bitrate,"Cached information differs from the verified backup. Disable metadata caching and refresh.");
    }
    let backup_stamp = stamp(&backup)?;
    if let Some(log) = pending {
        log.record(src, &backup)?;
    }
    step(2);
    let parent = j.dest.parent().unwrap();
    fs::create_dir_all(parent)?;
    let tmp = tempfile::tempdir_in(parent)?;
    let stage = tmp.path().join(j.dest.file_name().unwrap());
    fs::copy(&backup, &stage)?;
    if timed.is_some() || j.target.is_some() || j.tags != j.song.tags || cover.is_some() {
        let f = lofty::read_from_path(&stage)?;
        let kind = f.primary_tag_type();
        if mp3(&stage) {
            write_mp3(&stage, j, cover, timed)?;
        } else {
            let mut tag = f
                .primary_tag()
                .cloned()
                .or_else(|| f.first_tag().cloned())
                .unwrap_or_else(|| Tag::new(kind));
            if tag.tag_type() != kind {
                tag.re_map(kind);
            }
            for i in 0..LABEL.len() {
                if j.tags[i] == j.song.tags[i] {
                    continue;
                }
                if kind == TagType::VorbisComments {
                    continue;
                }
                let key =
                    field_key(i).with_context(|| format!("Unsupported field: {}", LABEL[i]))?;
                tag.remove_key(key);
                if IDS[i] == "TSSE" {
                    tag.remove_key(EncoderSoftware);
                }
                if !j.tags[i].is_empty() {
                    ensure!(
                        tag.insert_text(key, j.tags[i].clone()),
                        "Unsupported field: {}",
                        LABEL[i]
                    )
                }
            }
            if let Some(bytes) = cover {
                let mp4 = kind == TagType::Mp4Ilst;
                if mp4 {
                    if bytes.is_empty() && !tag.pictures().is_empty() {
                        tag.remove_picture(0);
                    }
                } else {
                    tag.remove_picture_type(PictureType::CoverFront);
                }
                if !bytes.is_empty() {
                    let mut picture = Picture::from_reader(&mut Cursor::new(bytes))?;
                    picture.set_pic_type(PictureType::CoverFront);
                    if mp4 {
                        tag.set_picture(0, picture)
                    } else {
                        tag.push_picture(picture)
                    }
                }
            }
            if kind == TagType::VorbisComments {
                write_vorbis(&stage, j, tag)?;
            } else if kind == TagType::Ape {
                let mut native = ApeTag::from(tag);
                if cover == Some(&[]) {
                    native.remove(FRONT)
                }
                native.save_to_path(&stage, WriteOptions::default())?;
            } else {
                tag.save_to_path(&stage, WriteOptions::default())?;
            }
        }
        let saved = read(&stage)?;
        if let Some(v) = j.target {
            ensure!(
                id3::Tag::read_from_path(&stage)?.version() == v,
                "ID3 version mismatch"
            );
        }
        if cover.is_none() {
            ensure!(saved.art == j.song.art, "Unexpected artwork change");
            if saved.art {
                ensure!(
                    artwork(&backup)? == artwork(&stage)?,
                    "Embedded cover changed unexpectedly"
                );
            }
        }
        for i in 0..LABEL.len() {
            if saved.tags[i] != j.tags[i] {
                if [5, 6].contains(&i)
                    && j.tags[i].parse::<u32>().is_ok()
                    && saved.tags[i].parse::<u32>() == j.tags[i].parse::<u32>()
                {
                    continue;
                }
                bail!("Could not verify {} in {}", LABEL[i], src.display())
            }
        }
        if let Some(bytes) = cover {
            let check = lofty::read_from_path(&stage)?;
            let front = check.primary_tag().and_then(|t| {
                if kind == TagType::Mp4Ilst {
                    t.pictures().first().filter(|_| !bytes.is_empty())
                } else {
                    t.get_picture_type(PictureType::CoverFront)
                }
            });
            let ape = check.primary_tag().and_then(ape_art);
            ensure!(
                ape.as_deref()
                    .or_else(|| front.map(|p| p.data()))
                    .unwrap_or_default()
                    == bytes,
                "Could not verify cover"
            );
        }
    }
    step(3);
    if let Some(time) = modified {
        preserve_time(&stage, time)?;
    }
    let verified = integrity::synced(&stage)?;
    if timed.is_some() || j.target.is_some() || j.tags != j.song.tags || cover.is_some() {
        integrity::verify_edit(&backup, &stage, Some(j))
            .with_context(|| format!("Audio check failed for {}", src.display()))?;
    } else {
        ensure!(original == verified, "Rename copy mismatch");
    }
    let backup_stamp = verified_backup_stamp(&backup, backup_stamp, original)?;
    validate(root, std::slice::from_ref(j))?;
    step(4);
    let install = || integrity::install(&stage, src, &j.dest, verified);
    let sidecar = if let Some((from, to)) = lrc_move(j)? {
        let hash = integrity::digest(&from)?;
        with_lrc(&from, &to, hash, install)?;
        Some(hash)
    } else {
        install()?;
        None
    };
    Ok(Undo {
        modified,
        sidecar,
        original: src.clone(),
        dest: j.dest.clone(),
        backup_stamp,
        original_hash: Some(original),
        backup,
        version: stamp(&j.dest)?,
    })
}
fn preserve_time(path: &Path, time: std::time::SystemTime) -> Result<()> {
    fs::File::open(path)?.set_modified(time)?;
    ensure!(
        path.metadata()?.modified()? == time,
        "Storage cannot preserve original modification time"
    );
    Ok(())
}
impl Undo {
    pub fn check_cleanup(&self, dir: &Path) -> Result<()> {
        ensure!(
            self.backup.starts_with(dir)
                && stamp(&self.backup)? == self.backup_stamp
                && stamp(&self.dest)? == self.version,
            "File changed since verification"
        );
        Ok(())
    }
    pub fn discard_verified(&self, dir: &Path) -> Result<()> {
        self.check_cleanup(dir)?;
        fs::remove_file(&self.backup)?;
        for parent in self.backup.ancestors().skip(1) {
            if parent == dir || fs::remove_dir(parent).is_err() {
                break;
            }
        }
        Ok(())
    }
    pub fn destination(&self) -> &Path {
        &self.dest
    }
    pub fn origin(&self) -> &Path {
        &self.original
    }
    pub fn restore(&self) -> Result<()> {
        ensure!(
            stamp(&self.dest)? == self.version,
            "Output changed since saving"
        );
        ensure!(
            stamp(&self.backup)? == self.backup_stamp,
            "Original backup changed since saving"
        );
        let tmp = tempfile::tempdir_in(self.original.parent().unwrap())?;
        let path = tmp.path().join("restore");
        fs::copy(&self.backup, &path)?;
        if let Some(time) = self.modified {
            preserve_time(&path, time)?;
        }
        let hash = integrity::synced(&path)?;
        ensure!(
            self.original_hash.is_none_or(|expected| expected == hash),
            "Original backup checksum mismatch"
        );
        ensure!(
            hash == integrity::digest(&self.backup)?,
            "Restore copy mismatch"
        );
        ensure!(
            stamp(&self.dest)? == self.version && stamp(&self.backup)? == self.backup_stamp,
            "Files changed during restore"
        );
        let install = || integrity::install(&path, &self.dest, &self.original, hash);
        if let Some(expected) = self.sidecar {
            with_lrc(
                &self.dest.with_extension("lrc"),
                &self.original.with_extension("lrc"),
                expected,
                install,
            )
        } else {
            install()
        }
    }
}

#[test]
fn track_edit_with_delayed_backup_metadata() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let path = root.join("15 - Test.flac");
    ensure!(
        std::process::Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=duration=0.3",
                "-metadata",
                "track=16"
            ])
            .arg(&path)
            .status()?
            .success(),
        "fixture"
    );
    let before = fs::read(&path)?;
    let song = read(&path)?;
    let mut tags = song.tags.clone();
    tags[5] = "15".into();
    let job = Job {
        song,
        tags,
        dest: path.clone(),
        target: None,
    };
    let undo = apply_progress(root, &job, None, false, None, |step| {
        if step == 3 {
            let folder = fs::read_dir(root.join(".groovetag-backups"))
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path();
            let copy = folder.join(path.file_name().unwrap());
            let old = stamp(&copy).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(15));
            fs::File::open(&copy)
                .unwrap()
                .set_modified(std::time::UNIX_EPOCH)
                .unwrap();
            assert_ne!(old, stamp(&copy).unwrap());
        }
    })?;
    assert_eq!(read(&path)?.tags[5], "15");
    undo.restore()?;
    assert_eq!(fs::read(path)?, before);
    Ok(())
}

#[test]
fn reject_changed_backup_bytes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("backup");
    fs::write(&path, b"original")?;
    let hash = integrity::digest(&path)?;
    let old = stamp(&path)?;
    let replacement = dir.path().join("replacement");
    fs::write(&replacement, b"modified")?;
    fs::rename(&replacement, &path)?;
    assert!(verified_backup_stamp(&path, old, hash).is_err());
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&path, &link)?;
    assert!(verified_backup_stamp(&link, old, hash).is_err());
    Ok(())
}
