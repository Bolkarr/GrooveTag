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
    app.open(root)?;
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
    assert_eq!(read(&path)?.tags[1], "Sun");
    app.revert()?;
    assert_eq!(read(&path)?.tags[1], "");
    app.songs[0].selected = true;
    app.tab = 1;
    app.edits[10] = "line one\nline two".into();
    let job = app.plan()?.pop().unwrap();
    std::fs::write(&path, b"changed")?;
    assert!(apply(root, &job, None).is_err());
    assert_eq!(std::fs::read(&path)?, b"changed");
    Ok(())
}
