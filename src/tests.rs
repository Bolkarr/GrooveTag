use super::{library::*, online::*};
use anyhow::Result;
use std::process::Command;

#[test]
fn batch() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let mut buf = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(32, 32).write_to(&mut buf, image::ImageFormat::Png)?;
    for ext in [
        "mp3", "flac", "ogg", "opus", "m4a", "wav", "aiff", "wv", "spx",
    ] {
        println!("{ext}");
        let path = root.join(format!("03 - Café.{ext}"));
        assert!(Command::new("ffmpeg")
            .args([
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=duration=0.15"
            ])
            .arg(&path)
            .status()?
            .success());
        let original = std::fs::read(&path)?;
        let song = read(&path)?;
        let mut tags = song.tags.clone();
        mask(&song, "%6 - %2", &mut tags, true, 1)?;
        tags[0] = "Björk".into();
        tags[2] = "Album".into();
        tags[6] = "1".into();
        tags[7] = "Various".into();
        let dest = root.join(mask(&song, "%aa/%3/%#-%6 %2", &mut tags, false, 1)?);
        assert!(dest.ends_with(format!("Various/Album/01-03 Café.{ext}")));
        assert!(mask(&song, "../%1", &mut tags, false, 1).is_err());
        let job = Job {
            target: None,
            song,
            tags,
            dest: dest.clone(),
        };
        std::fs::create_dir_all(dest.parent().unwrap())?;
        std::fs::write(&dest, b"occupied")?;
        assert!(validate(root, std::slice::from_ref(&job)).is_err());
        std::fs::remove_file(&dest)?;
        let undo = apply(root, &job, Some(buf.get_ref()))?;
        assert_eq!(artwork(&dest)?, *buf.get_ref());
        assert_eq!(read(&dest)?.tags[1], "Café");
        undo.restore()?;
        assert_eq!(std::fs::read(path)?, original);
    }
    Ok(())
}

#[test]
#[ignore]
fn live() -> Result<()> {
    for apple in [true, false] {
        let Reply::Albums(list) = search("Abbey Road", apple)? else {
            unreachable!()
        };
        let a = list
            .iter()
            .find(|a| a.artist.contains("Beatles"))
            .unwrap_or(&list[0]);
        println!("{a:?}");
        let Reply::Tracks(t) = tracks(a)? else {
            unreachable!()
        };
        println!("{} tracks", t.len());
        let Reply::Art(bytes) = art(a)? else {
            unreachable!()
        };
        image::load_from_memory(&bytes)?;
        println!("{} bytes", bytes.len());
    }
    Ok(())
}

#[test]
fn online_mapping_and_path_import() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let dir = root.join("Björk/Archive");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("02 - Snow.flac");
    assert!(Command::new("ffmpeg")
        .args([
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=0.1"
        ])
        .arg(&path)
        .status()?
        .success());
    let mut app = super::App {
        tab: 2,
        pattern: "%1/%3/%6 - %2".into(),
        ..Default::default()
    };
    app.navigate(root);
    wait_scan(&mut app);
    app.songs[0].selected = true;
    let jobs = app.plan()?;
    assert_eq!(&jobs[0].tags[..3], ["Björk", "Snow", "Archive"]);
    app.tab = 3;
    app.album = Some(Album {
        name: "Sessions".into(),
        artist: "North".into(),
        ..Default::default()
    });
    app.tracks.push(Track {
        title: "Sun".into(),
        seconds: None,
        disc: "1".into(),
        number: "2".into(),
        artist: "North".into(),
    });
    app.jobs = app.plan()?;
    app.save()?;
    wait_scan(&mut app);
    assert_eq!(read(&path)?.tags[1], "Sun");
    app.revert()?;
    wait_scan(&mut app);
    assert_eq!(read(&path)?.tags[1], "");
    app.songs[0].selected = true;
    app.tab = 1;
    app.edits[10] = "line one\nline two".into();
    app.enabled[10] = true;
    let job = app.plan()?.pop().unwrap();
    std::fs::write(&path, b"changed")?;
    assert!(apply(root, &job, None).is_err());
    assert_eq!(std::fs::read(&path)?, b"changed");
    Ok(())
}

fn wait_scan(app: &mut super::App) {
    let ctx = eframe::egui::Context::default();
    let start = std::time::Instant::now();
    while app.scanning() || app.writing.is_some() {
        app.poll_batch();
        assert!(start.elapsed().as_secs() < 10, "Scan timed out");
        app.finish_scan(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(5))
    }
}

#[test]
fn browser_workflow() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let folder = root.join("Session");
    std::fs::create_dir(&folder)?;
    let first = folder.join("01.flac");
    assert!(Command::new("ffmpeg")
        .args([
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=1.3",
            "-metadata",
            "artist=Orion"
        ])
        .arg(&first)
        .status()?
        .success());
    for name in ["02.flac", "03.flac", "04.flac"] {
        std::fs::copy(&first, folder.join(name))?;
    }
    std::fs::write(folder.join("bad.flac"), b"invalid")?;
    let mut app = super::App {
        ..Default::default()
    };
    app.navigate(root);
    app.cancel_scan();
    assert!(!app.scanning());
    assert!(app.songs.is_empty());
    app.navigate(root);
    app.navigate(&folder);
    wait_scan(&mut app);
    assert_eq!(app.root, folder);
    assert_eq!(app.songs.len(), 4);
    assert_eq!(app.browser.skipped, 1);
    assert_eq!(app.songs.iter().map(|s| s.secs).sum::<u64>(), 4);
    assert_eq!(
        app.songs.iter().map(|s| s.bytes).sum::<u64>(),
        4 * first.metadata()?.len()
    );
    let rows = app.rows();
    app.focus_row(0, &rows, false, false);
    app.focus_row(2, &rows, false, true);
    app.focus_row(3, &rows, false, false);
    assert_eq!(app.songs.iter().filter(|s| s.selected).count(), 3);
    app.select_rows(3);
    assert_eq!(app.rows(), [3]);
    app.filter = "orion".into();
    assert_eq!(app.rows(), [3]);
    app.filter = "01.flac".into();
    assert!(app.rows().is_empty());
    app.select_rows(4);
    assert_eq!(app.rows().len(), 4);
    app.focus_row(2, &rows, true, false);
    assert!(!app.songs[2].selected);
    app.songs[0].tags[5] = "10/13".into();
    app.songs[1].tags[5] = "2/12".into();
    app.sort_column(6, false);
    assert_eq!(app.songs[2].tags[5], "2/12");
    app.edit_one(0, &eframe::egui::Context::default());
    app.select_rows(0);
    assert!(app
        .plan()
        .err()
        .unwrap()
        .to_string()
        .contains("Single-track"));
    Ok(())
}

#[test]
fn checked_fields_and_masks() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("09 - STUDIO_NORTH - Blue_WAVES.flac");
    assert!(Command::new("ffmpeg")
        .args([
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=0.2",
            "-metadata",
            "artist=Keeps",
            "-metadata",
            "track=7",
            "-metadata",
            "genre=Jazz"
        ])
        .arg(&path)
        .status()?
        .success());
    let mut app = super::App {
        pattern: "%d - %1 - %2".into(),
        tab: 2,
        import_case: 3,
        import_spaces: true,
        ..Default::default()
    };
    app.navigate(dir.path());
    wait_scan(&mut app);
    app.songs[0].selected = true;
    let parsed = app.plan()?;
    assert_eq!(parsed[0].tags[0], "Studio North");
    assert_eq!(parsed[0].tags[1], "Blue Waves");
    assert_eq!(parsed[0].tags[5], "7");
    let song = &app.songs[0];
    let mut tags = song.tags.clone();
    assert!(mask(song, "%q - %1", &mut tags, false, 1).is_err());
    assert!(mask(
        song,
        "%f/{albumartist|Various}/%6 - %1",
        &mut tags,
        false,
        1
    )?
    .ends_with("flac/Various/07 - Keeps.flac"));
    mask(song, "%d - %d - %2", &mut tags, true, 1)?;
    assert_eq!(tags[1], "Blue_WAVES");
    app.tab = 1;
    app.edits[0] = "Do not apply".into();
    app.edits[8] = "Composer".into();
    app.edits[12] = "Conductor".into();
    for n in [4, 8, 12] {
        app.enabled[n] = true;
    }
    app.jobs = app.plan()?;
    app.save()?;
    wait_scan(&mut app);
    assert_eq!(app.songs[0].tags[0], "Keeps");
    assert_eq!(app.songs[0].tags[4], "");
    app.tab = 0;
    app.pattern = "%co - %cp".into();
    app.songs[0].selected = true;
    assert!(app.plan()?[0].dest.ends_with("Conductor - Composer.flac"));
    app.undo = serde_json::from_slice(&serde_json::to_vec(&app.undo)?)?;
    app.revert()?;
    wait_scan(&mut app);
    assert_eq!(app.songs[0].tags[4], "Jazz");
    app.reset();
    app.extra = true;
    app.songs[0].selected = true;
    let mut second = app.songs[0].clone();
    second.path = dir.path().join("other.flac");
    std::fs::copy(&path, &second.path)?;
    second.version = stamp(&second.path)?;
    second.tags[5] = "8".into();
    app.songs.push(second);
    let ctx = super::eg::Context::default();
    let _ = ctx.run(Default::default(), |ctx| app.tag_editor(ctx));
    assert!(app.enabled[0] && app.enabled[4]);
    assert!(!app.enabled[5] && app.mixed[5]);
    assert!(!app.enabled[9]);
    app.enabled[4] = false;
    let _ = ctx.run(Default::default(), |ctx| app.tag_editor(ctx));
    assert!(!app.enabled[4]);
    app.edits[0] = "New shared artist".into();
    assert_eq!(app.plan()?[1].tags[5], "8");
    Ok(())
}

#[test]
fn editor_roundtrip() -> Result<()> {
    use id3::{TagLike, Version};
    let dir = tempfile::tempdir()?;
    let mut buf = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(41, 31).write_to(&mut buf, image::ImageFormat::Png)?;
    for (name, v) in [
        ("new.mp3", Version::Id3v24),
        ("old.mp3", Version::Id3v23),
        ("test.flac", Version::Id3v24),
    ] {
        let p = dir.path().join(name);
        assert!(Command::new("ffmpeg")
            .args([
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=duration=0.15"
            ])
            .arg(&p)
            .status()?
            .success());
        if name == "old.mp3" {
            let mut t = id3::Tag::new();
            t.set_title("Keep");
            t.add_frame(id3::frame::ExtendedText {
                description: "UNKNOWN".into(),
                value: "saved".into(),
            });
            t.write_to_path(&p, v)?;
        }
        if name == "new.mp3" {
            id3::Tag::remove_from_path(&p)?;
        }
        let mut app = super::App {
            root: dir.path().into(),
            songs: vec![read(&p)?],
            ..Default::default()
        };
        app.edit_one(0, &Default::default());
        for i in 0..LABEL.len() {
            app.enabled[i] = true;
            app.edits[i] = match IDS[i] {
                "TDRC" | "TDOR" | "TDRL" | "TDEN" | "TDTG" => "2025",
                "TRCK" | "TPOS" | "TCMP" | ":PODCAST" => "1",
                "TLAN" => "eng",
                "POPM" | "TBPM" | "TDLY" | "TLEN" => "120",
                "TMCL" | "TIPL" => "guitar=Zoë",
                id if id.starts_with('W') => "https://example.org",
                "USLT" => "First line\nDeuxième",
                "TCON" => "Jazz",
                _ => LABEL[i],
            }
            .to_string();
        }
        app.cover = Some(buf.get_ref().clone());
        app.jobs = app.plan()?;
        app.save()?;
        wait_scan(&mut app);
        assert_eq!(artwork(&p)?, *buf.get_ref());
        assert!(app.texture.is_some());
        if mp3(&p) {
            let t = id3::Tag::read_from_path(&p)?;
            assert_eq!(t.version(), v);
            if v == Version::Id3v23 {
                assert!(t
                    .extended_texts()
                    .any(|f| f.description == "UNKNOWN" && f.value == "saved"));
            }
        }
        let song = read(&p)?;
        let tags = song.tags.clone();
        apply(
            dir.path(),
            &Job {
                target: None,
                song,
                tags,
                dest: p.clone(),
            },
            Some(&[]),
        )?;
        assert!(!read(&p)?.art);
    }
    Ok(())
}
#[test]
fn embed_album_and_restart_undo() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let mut buf = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(35, 30).write_to(&mut buf, image::ImageFormat::Jpeg)?;
    let mut app = super::App {
        root: root.into(),
        tab: 1,
        number: true,
        start: 1,
        step: 2,
        padding: 3,
        restart: 2,
        ..Default::default()
    };
    for (i, disc) in [1, 1, 2].iter().enumerate() {
        let p = root.join(format!("{i}.flac"));
        assert!(Command::new("ffmpeg")
            .args([
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=duration=0.15",
                "-metadata",
                &format!("disc={disc}")
            ])
            .arg(&p)
            .status()?
            .success());
        let mut s = read(&p)?;
        s.selected = true;
        app.songs.push(s);
    }
    app.cover = Some(buf.get_ref().clone());
    app.jobs = app.plan()?;
    app.save()?;
    wait_scan(&mut app);
    for (i, track) in ["001", "003", "001"].iter().enumerate() {
        let p = root.join(format!("{i}.flac"));
        assert_eq!(artwork(&p)?, *buf.get_ref());
        assert_eq!(read(&p)?.tags[5], *track);
    }
    app.tab = 0;
    app.pattern = "Disc %#/%6 - %7".into();
    for s in &mut app.songs {
        s.selected = true;
    }
    app.jobs = app.plan()?;
    app.save()?;
    wait_scan(&mut app);
    let records: Vec<Undo> = serde_json::from_slice(&serde_json::to_vec(&app.undo)?)?;
    for u in records {
        u.restore()?;
    }
    assert!((0..3).all(|n| root.join(format!("{n}.flac")).exists()));
    Ok(())
}

#[test]
fn unchecked_and_sequential_edits() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = super::App {
        root: dir.path().into(),
        tab: 1,
        ..Default::default()
    };
    for name in ["One", "Skip", "Two"] {
        let prefix = if name == "Skip" { "" } else { "keep-track-" };
        let path = dir.path().join(format!("{prefix}{name}.flac"));
        assert!(Command::new("ffmpeg")
            .args([
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=duration=0.1",
                "-metadata",
                "artist=Orion",
                "-metadata",
                &format!("title={name}")
            ])
            .arg(&path)
            .status()?
            .success());
        let mut song = read(&path)?;
        song.selected = true;
        app.songs.push(song);
    }
    app.load_unchecked();
    assert!(app.mixed[1]);
    assert_eq!(app.edits[0], "Orion");
    app.enabled[0] = true;
    app.edits[0] = "new".into();
    app.load_unchecked();
    assert_eq!(app.edits[0], "new");
    app.enabled[0] = false;
    app.load_unchecked();
    assert_eq!(app.edits[0], "Orion");
    let ctx = eframe::egui::Context::default();
    app.filter = "keep-track-".into();
    app.edit_one(0, &ctx);
    assert_eq!(app.rows(), vec![0, 2]);
    app.enabled[4] = true;
    app.edits[4] = "Pop".into();
    app.save_track(&ctx, Some(app.rows()[1]))?;
    assert_eq!(read(&app.songs[0].path)?.tags[4], "Pop");
    assert_eq!(app.edits[1], "Two");
    assert!(!app.enabled[4]);
    assert!(app.songs[1].tags[4].is_empty());
    let p = app.songs[2].path.clone();
    app.enabled[4] = true;
    app.edits[4] = "Rock".into();
    std::fs::write(&p, b"changed")?;
    assert!(app.save_track(&ctx, Some(0)).is_err());
    assert_eq!(app.browser.single, Some(p));
    assert_eq!(app.edits[4], "Rock");
    Ok(())
}

#[test]
fn filtered_header_and_disc_mapping() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut app = super::App {
        root: tmp.path().into(),
        tab: 3,
        album: Some(Album {
            name: "Live".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    for disc in [1, 2] {
        let path = tmp.path().join(format!("sample-disc-{disc}.flac"));
        assert!(Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=duration=0.15",
                "-metadata",
                &format!("disc={disc}"),
                "-metadata",
                "track=1",
                "-metadata",
                "title=Keep"
            ])
            .arg(&path)
            .status()?
            .success());
        app.songs.push(read(&path)?);
        app.tracks.insert(
            0,
            Track {
                title: format!("Title {disc}"),
                number: "1".into(),
                disc: disc.to_string(),
                artist: "Remote".into(),
                seconds: Some(10),
            },
        );
    }
    app.check_list(&app.rows(), true);
    app.filter = "sample-disc-2".into();
    app.check_list(&app.rows(), false);
    assert!(app.songs[0].selected && !app.songs[1].selected);
    app.check_list(&app.rows(), true);
    app.filter.clear();
    app.mapping.use_positions = true;
    app.mapping.fields[0] = false;
    let jobs = app.plan()?;
    assert_eq!(jobs[0].tags[1], "Title 1");
    assert_eq!(jobs[1].tags[1], "Title 2");
    assert_eq!(jobs[1].tags[0], "");
    app.mapping.fill_only = true;
    assert_eq!(app.plan()?[0].tags[1], "Keep");
    app.songs[0].tags[6].clear();
    assert!(app.plan().is_err());
    app.mapping.folder_disc = true;
    let mut song = app.songs[0].clone();
    song.path = "Set/CD 01/song.flac".into();
    assert_eq!(app.mapping.index(&song, 0, &app.tracks, 0)?, 1);
    song.path = "Set/Disc 2/song.flac".into();
    assert_eq!(app.mapping.index(&song, 0, &app.tracks, 0)?, 0);
    song.tags[6] = "1".into();
    assert!(app.mapping.index(&song, 0, &app.tracks, 0).is_err());
    app.check_list(&app.rows(), false);
    assert!(app.songs.iter().all(|s| !s.selected));
    Ok(())
}

#[test]
fn corrupt_file_stops_verified_batch() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut app = super::App {
        root: tmp.path().into(),
        tab: 1,
        ..Default::default()
    };
    app.browser.prefs.write_workers = 1;
    let good = tmp.path().join("first.flac");
    assert!(Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", "sine=duration=1"])
        .arg(&good)
        .status()?
        .success());
    let bytes = std::fs::read(&good)?;
    let bad = tmp.path().join("damaged.flac");
    let mut damaged = bytes.clone();
    let i = damaged.len() - 50;
    damaged[i] ^= 0x1;
    std::fs::write(&bad, &damaged)?;
    let last = tmp.path().join("last.flac");
    std::fs::copy(&good, &last)?;
    for path in [&good, &bad, &last] {
        app.songs.push(read(path)?);
    }
    app.check_list(&app.rows(), true);
    app.enabled[0] = true;
    app.edits[0] = "New artist".into();
    app.jobs = app.plan()?;
    app.save()?;
    wait_scan(&mut app);
    assert_eq!(app.undo.len(), 1, "{}", app.status);
    assert!(app.write_failure.as_ref().unwrap().contains("damaged.flac"));
    let reports: Vec<_> = std::fs::read_dir(tmp.path().join(".groovetag-backups"))?
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.to_string_lossy().ends_with(".error.txt"))
        .collect();
    assert_eq!(reports.len(), 1);
    assert!(std::fs::read_to_string(&reports[0])?.contains("damaged.flac"));
    assert_eq!(read(&good)?.tags[0], "New artist");
    assert_eq!(std::fs::read(&bad)?, damaged);
    assert_eq!(std::fs::read(&last)?, bytes);
    app.revert()?;
    wait_scan(&mut app);
    assert_eq!(std::fs::read(&good)?, bytes);
    Ok(())
}

#[test]
fn cancel_in_last_subfolder() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let child = tmp.path().join("Album");
    std::fs::create_dir(&child)?;
    std::fs::write(child.join("track.mp3"), [])?;
    let calls = std::cell::Cell::new(0);
    let mut skipped = 0;
    let result = scan(tmp.path(), true, &mut vec![], &mut skipped, &|_, _| {
        calls.set(calls.get() + 1);
        calls.get() == 1
    });
    assert!(result.is_err());
    assert_eq!(skipped, 0);
    Ok(())
}

#[test]
fn release_scan_and_restart() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let src = root.join("Café.flac");
    assert!(Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", "sine=duration=0.02"])
        .arg(&src)
        .status()?
        .success());
    let original = std::fs::read(&src)?;
    let count = std::env::var("GROOVETAG_SCAN_COUNT")
        .ok()
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(25);
    for n in 1..count {
        std::fs::copy(&src, root.join(format!("{n}.flac")))?;
    }
    let now = std::time::Instant::now();
    let mut songs = vec![];
    scan(root, true, &mut songs, &mut 0, &|_, _| true)?;
    assert_eq!(songs.len(), count);
    eprintln!("Scanned {count} FLAC files in {:?}", now.elapsed());
    let song = read(&src)?;
    let mut tags = song.tags.clone();
    tags[1] = "Björk".into();
    let dest = root.join("Björk.flac");
    let undo = apply(
        root,
        &Job {
            song,
            tags,
            dest: dest.clone(),
            target: None,
        },
        None,
    )?;
    assert_eq!(read(&dest)?.tags[1], "Björk");
    assert!(!src.exists());
    let state = serde_json::to_vec(&undo)?;
    drop(undo);
    let restored: Undo = serde_json::from_slice(&state)?;
    restored.restore()?;
    assert_eq!(std::fs::read(src)?, original);
    assert!(!dest.exists());
    Ok(())
}

#[test]
fn timed_rename_and_undo() -> Result<()> {
    let d = tempfile::tempdir()?;
    let old = d.path().join("song.flac");
    let new = d.path().join("disc/new.flac");
    assert!(Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", "sine=duration=0.1"])
        .arg(&old)
        .status()?
        .success());
    let a = old.with_extension("lrc");
    let b = new.with_extension("lrc");
    let text = "[00:10.05]音楽";
    std::fs::write(&a, text)?;
    let song = read(&old)?;
    let job = Job {
        dest: new.clone(),
        target: None,
        tags: song.tags.clone(),
        song,
    };
    let u = apply(d.path(), &job, None)?;
    assert!(!a.exists() && new.exists());
    assert_eq!(std::fs::read_to_string(&b)?, text);
    u.restore()?;
    assert!(old.exists() && !b.exists());
    assert_eq!(std::fs::read_to_string(&a)?, text);
    std::fs::write(&b, "existing")?;
    assert!(lrc_move(&job).is_err());
    assert_eq!(std::fs::read_to_string(&b)?, "existing");
    Ok(())
}

#[test]
fn cleanup_checks_entire_batch_before_removing_originals() -> Result<()> {
    use std::fs;
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let first = root.join("one.flac");
    assert!(Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", "sine=duration=0.1"])
        .arg(&first)
        .status()?
        .success());
    let second = root.join("two.flac");
    fs::copy(&first, &second)?;
    let mut jobs = Vec::new();
    for dest in [first, second.clone()] {
        let song = read(&dest)?;
        let mut tags = song.tags.clone();
        tags[0] = "Changed".into();
        jobs.push(Job {
            song,
            tags,
            dest,
            target: None,
        });
    }
    let journal = super::archive::journal(root, &jobs, false)?;
    let expected = stamp(&journal)?;
    let unrelated = journal.parent().unwrap().join("other.journal");
    fs::write(&unrelated, b"keep")?;
    let saved = jobs
        .iter()
        .map(|job| apply(root, job, None))
        .collect::<Result<Vec<_>>>()?;
    let mut wrong = expected;
    wrong[1] += 1;
    assert!(super::cleanup_batch(&journal, wrong, &saved).is_err());
    for u in &saved {
        u.check_cleanup(journal.parent().unwrap())?;
    }
    fs::write(&second, b"external change")?;
    assert!(super::cleanup_batch(&journal, expected, &saved).is_err());
    assert!(journal.exists());
    saved[0].check_cleanup(journal.parent().unwrap())?;
    assert_eq!(fs::read(&unrelated)?, b"keep");
    assert_eq!(fs::read(second)?, b"external change");
    Ok(())
}

#[test]
fn late_stop_retains_recovery_after_last_worker_finishes() -> Result<()> {
    use super::{App, Batch, WriteEvent};
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let path = root.join("before.flac");
    assert!(Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", "sine=duration=0.1"])
        .arg(&path)
        .status()?
        .success());
    let song = read(&path)?;
    let dest = root.join("after.flac");
    let job = Job {
        tags: song.tags.clone(),
        song,
        dest: dest.clone(),
        target: None,
    };
    let journal = super::archive::journal(root, std::slice::from_ref(&job), false)?;
    let saved = apply(root, &job, None)?;
    let (tx, receive) = std::sync::mpsc::channel();
    tx.send(WriteEvent::Saved(0, saved)).unwrap();
    tx.send(WriteEvent::Done).unwrap();
    let mut app = App {
        root: root.into(),
        progress: vec![(dest, 0)],
        writing: Some(Batch {
            receive,
            stop: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
            total: 1,
            completed: 0,
            saved: vec![],
            errors: vec![],
            cleanup: true,
            journal_stamp: stamp(&journal)?,
            journal: journal.clone(),
        }),
        ..Default::default()
    };
    wait_scan(&mut app);
    assert!(journal.exists());
    assert_eq!(app.undo.len(), 1);
    app.revert()?;
    wait_scan(&mut app);
    assert!(path.exists());
    Ok(())
}

#[test]
fn timed_mp3_preserves_plain_and_undo() -> Result<()> {
    use id3::{frame::Lyrics, Tag, TagLike, Version};
    let tmp = tempfile::tempdir()?;
    for version in [Version::Id3v23, Version::Id3v24] {
        let path = tmp.path().join(format!("{version:?}.mp3"));
        assert!(Command::new("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "sine=duration=1"])
            .arg(&path)
            .status()?
            .success());
        let mut tag = Tag::new();
        tag.add_frame(Lyrics {
            lang: "eng".into(),
            description: "Plain".into(),
            text: "Keep me".into(),
        });
        tag.write_to_path(&path, version)?;
        let original = std::fs::read(&path)?;
        let cues = vec![(12, "Café".into()), (502, "音楽".into())];
        let undo = embed_timed(tmp.path(), &read(&path)?, &cues)?;
        assert_eq!(timed_text(&path)?, "[00:00.012]Café\n[00:00.502]音楽\n");
        undo.restore()?;
        assert_eq!(std::fs::read(&path)?, original);
        embed_timed(tmp.path(), &read(&path)?, &cues)?;
        let song = read(&path)?;
        let mut tags = song.tags.clone();
        tags[0] = "Later edit".into();
        apply(
            tmp.path(),
            &Job {
                dest: path.clone(),
                song,
                tags,
                target: None,
            },
            None,
        )?;
        assert_eq!(timed_text(&path)?, "[00:00.012]Café\n[00:00.502]音楽\n");
        // A trailing byte after the final timestamp breaks strict ID3 readers.
        let encoded = std::fs::read(&path)?;
        let at = encoded.windows(4).position(|w| w == b"SYLT").unwrap();
        let len = encoded[at + 7] as usize;
        assert!(len < 128 && encoded[at + 4..at + 7] == [0; 3]);
        assert_eq!(
            &encoded[at + 10 + len - 4..at + 10 + len],
            &502u32.to_be_bytes()
        );
        if let Some(out) = std::env::var_os("GROOVETAG_SYLT_FIXTURES") {
            std::fs::copy(
                &path,
                std::path::Path::new(&out).join(path.file_name().unwrap()),
            )?;
        }
        let next = embed_timed(tmp.path(), &read(&path)?, &cues[..1])?;
        assert_eq!(timed_text(&path)?, "[00:00.012]Café\n");
        next.restore()?;
        assert_ne!(std::fs::read(&path)?, original);
        assert!(undo.restore().is_err());
    }
    Ok(())
}

#[test]
fn rollback_preserves_original_and_recovery_map() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut app = super::App {
        root: tmp.path().into(),
        tab: 1,
        ..Default::default()
    };
    let good = tmp.path().join("first.flac");
    assert!(Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", "sine=duration=1"])
        .arg(&good)
        .status()?
        .success());
    let bytes = std::fs::read(&good)?;
    let bad = tmp.path().join("damaged.flac");
    let mut damaged = bytes.clone();
    let i = damaged.len() - 50;
    damaged[i] ^= 0x1;
    std::fs::write(&bad, &damaged)?;
    let last = tmp.path().join("last.flac");
    std::fs::copy(&good, &last)?;
    for path in [&good, &bad, &last] {
        app.songs.push(read(path)?);
    }
    app.check_list(&app.rows(), true);
    app.enabled[0] = true;
    app.edits[0] = "New artist".into();
    app.jobs = app.plan()?;
    app.browser.prefs.rollback = true;
    app.browser.prefs.preserve_time = true;
    let time = good.metadata()?.modified()?;
    app.save()?;
    wait_scan(&mut app);
    assert!(app.undo.is_empty(), "{}", app.status);
    assert_eq!(good.metadata()?.modified()?, time);
    assert_eq!(std::fs::read(&good)?, bytes);
    assert_eq!(std::fs::read(&bad)?, damaged);
    assert!(super::recovery::pending(tmp.path()));
    assert!(app.browser.recovery_notice);
    let entry = tmp
        .path()
        .join(".groovetag-backups")
        .read_dir()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "journal"))
        .unwrap();
    assert!(super::recovery::report(&entry)?.contains("first.flac"));
    Ok(())
}

#[test]
fn parallel_write_preferences() {
    let mut prefs: super::Prefs = serde_json::from_str("{}").unwrap();
    assert_eq!(prefs.write_workers, 8);
    prefs.write_workers = 3;
    let saved: super::Prefs =
        serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
    assert_eq!(saved.write_workers, 3);
}
