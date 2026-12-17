// Browser-only acceleration. Never consulted by writes or integrity checks.
use super::*;
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::{
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    sync::atomic::{AtomicBool, Ordering},
};

pub fn location() -> Option<PathBuf> {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|p| PathBuf::from(p).join(".cache"))
                .filter(|p| p.is_absolute())
        })
        .map(|p| p.join("groovetag/metadata-v1.sqlite"))
}
fn open(path: &Path) -> Result<Connection> {
    let dir = path.parent().context("No cache directory")?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let meta = dir.symlink_metadata()?;
    ensure!(
        meta.is_dir() && meta.permissions().mode() & 0o077 == 0,
        "Cache requires private directory"
    );
    if let Ok(m) = path.symlink_metadata() {
        ensure!(m.is_file() && m.nlink() == 1, "Invalid cache");
    }
    let db = Connection::open(path)?;
    db.busy_timeout(std::time::Duration::ZERO)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA cache_size=-4096; PRAGMA max_page_count=65536;
    CREATE TABLE IF NOT EXISTS tracks(path BLOB PRIMARY KEY, stamp BLOB, payload BLOB, digest BLOB) WITHOUT ROWID;")?;
    Ok(db)
}
type Key = [u8; 56];
fn key(path: &Path) -> Result<(Key, [u64; 4])> {
    let meta = path.symlink_metadata()?;
    let version = file_stamp(&meta)?;
    let mut k = [0; 56];
    for (chunk, v) in k.chunks_exact_mut(8).zip(version.into_iter().chain([
        meta.dev(),
        meta.mtime() as u64,
        meta.mtime_nsec() as u64,
    ])) {
        chunk.copy_from_slice(&v.to_le_bytes());
    }
    Ok((k, version))
}
fn checksum(path: &Path, k: &Key, data: &[u8]) -> [u8; 32] {
    Sha256::new()
        .chain_update(path.as_os_str().as_encoded_bytes())
        .chain_update(k)
        .chain_update(data)
        .finalize()
        .into()
}
fn hit(db: &Connection, path: &Path, k: &Key, version: [u64; 4]) -> Result<Song> {
    let mut stmt = db.prepare_cached(
        "SELECT payload,digest FROM tracks WHERE path=?1 AND stamp=?2 AND length(payload)<=262144",
    )?;
    let (data, hash): (Vec<u8>, Vec<u8>) = stmt
        .query_row(params![path.as_os_str().as_encoded_bytes(), &k[..]], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    ensure!(hash == checksum(path, k, &data), "Cache mismatch");
    let (art, bitrate, secs, pairs): (bool, u32, u64, Vec<(usize, String)>) =
        serde_json::from_slice(&data)?;
    let mut tags = Fields::default();
    for (i, v) in pairs {
        *tags.get_mut(i).context("Invalid field")? = v;
    }
    Ok(Song {
        path: path.to_owned(),
        version,
        bytes: version[1],
        art,
        bitrate,
        secs,
        tags,
        selected: false,
        search: None,
        cached: true,
    })
}
fn store(db: &Connection, s: &Song, k: &Key) -> Result<()> {
    let pairs: Vec<_> = s
        .tags
        .iter()
        .enumerate()
        .filter(|(_, v)| !v.is_empty())
        .collect();
    let data = serde_json::to_vec(&(s.art, s.bitrate, s.secs, pairs))?;
    if data.len() <= 262144 {
        let hash = checksum(&s.path, k, &data);
        db.prepare_cached("INSERT OR REPLACE INTO tracks VALUES (?1,?2,?3,?4)")?
            .execute(params![
                s.path.as_os_str().as_encoded_bytes(),
                &k[..],
                data,
                &hash[..]
            ])?;
    }
    Ok(())
}
pub fn browse(
    root: &Path,
    cache: Option<&Path>,
    workers: usize,
    stop: &AtomicBool,
    progress: impl Fn(usize, usize),
) -> Result<(Vec<Song>, usize, usize)> {
    let mut db = cache.and_then(|p| open(p).ok());
    let mut skipped = 0;
    let mut songs = Vec::new();
    let mut pending = Vec::new();
    let active = || !stop.load(Ordering::Relaxed);
    walk(root, true, &mut skipped, &|_| active(), &mut |path| {
        let (k, version) = key(&path)?;
        if let Some(s) = db.as_ref().and_then(|c| hit(c, &path, &k, version).ok()) {
            songs.push(s);
        } else {
            pending.push((path, k));
        }
        if (songs.len() + pending.len()) % 128 == 0 {
            progress(songs.len(), 0);
        }
        Ok(())
    })?;
    let hits = songs.len();

    for chunk in pending.chunks(512) {
        ensure!(active(), "Scan cancelled");
        let results: Vec<std::sync::OnceLock<Option<Song>>> =
            (0..chunk.len()).map(|_| Default::default()).collect();
        crate::convert::parallel(chunk.len(), workers.clamp(1, 8), stop, |i| {
            let (path, k) = &chunk[i];
            results[i].get_or_init(|| {
                let s = read(path).ok()?;
                (key(path).ok()?.0 == *k).then_some(s)
            });
            true
        });
        ensure!(active(), "Scan cancelled");
        let tx = db.as_mut().and_then(|c| c.transaction().ok());
        for (result, (_, k)) in results.into_iter().zip(chunk) {
            if let Some(s) = result.into_inner().flatten() {
                if let Some(c) = &tx {
                    let _ = store(c, &s, k);
                }
                songs.push(s);
            } else {
                skipped += 1;
            }
        }
        if let Some(t) = tx {
            let _ = t.commit();
        }
        progress(songs.len(), skipped);
    }
    for song in &mut songs {
        ensure!(active(), "Scan cancelled");
        song.index_search();
    }
    ensure!(active(), "Scan cancelled");
    Ok((songs, skipped, hits))
}

pub fn clear(path: &Path) -> Result<()> {
    if !path.try_exists()? {
        return Ok(());
    }
    let db = open(path)?;
    db.execute_batch("PRAGMA secure_delete=ON;DELETE FROM tracks;VACUUM;")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incremental_and_untrusted_cache() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("music");
        fs::create_dir(&root)?;
        let path = root.join("Björk.flac");
        let cache = tmp.path().join("private/metadata.sqlite");
        ensure!(
            std::process::Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=duration=0.1",
                    "-metadata",
                    "title=Original"
                ])
                .arg(&path)
                .status()?
                .success(),
            "fixture"
        );
        let original = fs::read(&path)?;
        let stop = AtomicBool::default();
        let run = || browse(&root, Some(&cache), 3, &stop, |_, _| {});
        assert_eq!(run()?.2, 0);
        let (songs, skipped, hits) = run()?;
        assert_eq!((skipped, hits), (0, 1));
        assert!(crate::visible(&songs[0], "björk"));
        assert!(!songs[0].selected);
        let db = open(&cache)?;
        db.execute("UPDATE tracks SET payload=x'ff'", [])?;
        assert_eq!(run()?.2, 0);
        let mut bad = songs[0].clone();
        bad.tags[1] = "Bogus".into();
        store(&db, &bad, &key(&path)?.0)?;
        let song = run()?.0.remove(0);
        assert_eq!(song.tags[1], "Bogus");
        let mut tags = song.tags.clone();
        tags[0] = "New".into();
        let job = Job {
            song,
            tags,
            dest: path.clone(),
            target: None,
        };
        assert!(apply(&root, &job, None)
            .err()
            .unwrap()
            .to_string()
            .contains("Cached information"));
        assert_eq!(fs::read(&path)?, original);
        let other = root.join("copy.flac");
        fs::copy(&path, &other)?;
        assert_eq!(run()?.2, 1);
        fs::write(&path, &original)?;
        let (songs, _, hits) = run()?;
        assert_eq!(hits, 1);
        assert_eq!(songs.len(), 2);
        assert!(songs.iter().all(|s| s.tags[1] == "Original"));
        fs::remove_file(&other)?;
        assert_eq!(run()?.0.len(), 1);
        let song = run()?.0.remove(0);
        let mut tags = song.tags.clone();
        tags[0] = "New".into();
        let undo = apply(
            &root,
            &Job {
                song,
                tags,
                dest: path.clone(),
                target: None,
            },
            None,
        )?;
        assert_eq!(run()?.0[0].tags[0], "New");
        undo.restore()?;
        assert_eq!(run()?.0[0].tags[0], "");
        assert_eq!(fs::read(&path)?, original);
        stop.store(true, Ordering::Relaxed);
        assert!(run().is_err());
        stop.store(false, Ordering::Relaxed);
        drop(db);
        clear(&cache)?;
        assert_eq!(run()?.2, 0);
        fs::write(&cache, b"broken database")?;
        assert_eq!(run()?.0.len(), 1);
        Ok(())
    }
}
