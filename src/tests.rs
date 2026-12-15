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
        recursive: true,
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
    while app.scanning() {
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
        recursive: true,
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
    app.revert()?;
    wait_scan(&mut app);
    assert_eq!(app.songs[0].tags[4], "Jazz");
    Ok(())
}
