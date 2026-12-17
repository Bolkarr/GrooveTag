use super::*;
use sha2::{Digest, Sha256};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

type Query = (String, String, Provider);
struct Entry {
    key: [u8; 32],
    at: Instant,
    value: Reply,
}
static CACHE: Mutex<VecDeque<Entry>> = Mutex::new(VecDeque::new());
fn cached(key: &str, token: &str, load: impl FnOnce() -> Result<Reply>) -> Result<Reply> {
    let key: [u8; 32] = Sha256::new()
        .chain_update(Sha256::digest(token))
        .chain_update(key)
        .finalize()
        .into();
    {
        let mut c = CACHE.lock().unwrap();
        c.retain(|e| e.at.elapsed() < Duration::from_secs(600));
        if let Some(e) = c.iter().find(|e| e.key == key) {
            return Ok(e.value.clone());
        }
    }
    let value = load()?;
    if matches!(&value,Reply::Albums(x) if x.len()<=50)
        || matches!(&value,Reply::Tracks(x) if x.len()<=200)
    {
        let mut c = CACHE.lock().unwrap();
        if c.len() >= 48 {
            c.pop_front();
        }
        c.push_back(Entry {
            key,
            at: Instant::now(),
            value: value.clone(),
        });
    }
    Ok(value)
}
pub(super) fn clear() {
    CACHE.lock().unwrap().clear()
}
pub(super) fn load(album: &Album, token: &str) -> Result<Reply> {
    let id = album.id.strip_prefix("d:");
    cached(
        &format!("tracks:{}", album.id),
        if id.is_some() { token } else { "" },
        || match id {
            Some(id) => discogs::tracks(id, token),
            None => tracks(album),
        },
    )
}
fn page(q: Query, skip: usize, token: &str) -> Result<Reply> {
    let token = if q.2 == Provider::Discogs { token } else { "" };
    cached(&format!("page:{skip}:{q:?}"), token, || match q.2 {
        Provider::Discogs => discogs::search(token, &q.0, &q.1, skip),
        _ => search_page(&q.0, q.2 == Provider::Apple, skip),
    })
}
pub(super) fn search(queries: Vec<Query>, skip: usize, token: String) -> Result<Reply> {
    if queries.len() == 1 {
        return page(queries.into_iter().next().unwrap(), skip, &token);
    }
    std::thread::scope(|scope| {
        let jobs: Vec<_> = queries
            .into_iter()
            .map(|q| {
                let token = &token;
                (q.2, scope.spawn(move || page(q, skip, token)))
            })
            .collect();
        let mut rows = vec![];
        let mut failures = vec![];
        let mut more = false;
        for (source, job) in jobs {
            match job.join() {
                Ok(Ok(Reply::Albums(mut a))) => {
                    more |= a.len() >= 12;
                    rows.append(&mut a)
                }
                Ok(Err(e)) => failures.push(format!("{source:?} • {e}")),
                _ => failures.push(format!("{source:?} worker stopped")),
            }
        }
        ensure!(!rows.is_empty(), "{}", failures.join(" • "));
        Ok(Reply::Combined(rows, more, failures.join(" • ")))
    })
}
pub(super) fn value<'a>(r: &'a Release, t: &Track, slot: usize) -> Result<&'a str> {
    let track = if matches!(slot, 0 | 1 | 5 | 6) {
        let mut matches = r
            .tracks
            .iter()
            .filter(|x| !t.number.is_empty() && x.number == t.number && x.disc == t.disc);
        let found = matches.next().context("Missing disc/track match")?;
        ensure!(matches.next().is_none(), "Ambiguous disc/track match");
        found
    } else {
        r.tracks.first().context("Load tracks first")?
    };
    Ok(matching::values(&r.album, track)[slot])
}
pub(super) fn merge(
    base: &Release,
    rows: &[Release],
    fields: &[bool; 11],
    sources: &[Option<String>; 11],
) -> Result<(Album, Vec<Track>)> {
    let mut a = base.album.clone();
    let mut tracks = base.tracks.clone();
    for (slot, id) in sources.iter().enumerate() {
        let Some(id) = id else { continue };
        if !fields[slot] {
            continue;
        }
        let r = rows
            .iter()
            .find(|r| r.album.id == *id)
            .context("Missing source edition")?;
        for (t, original) in tracks.iter_mut().zip(&base.tracks) {
            let v = value(r, original, slot).with_context(|| {
                format!(
                    "{} • {} • {}",
                    id,
                    original.title,
                    LABEL[matching::IMPORT[slot]]
                )
            })?;
            let dst = match slot {
                0 => &mut t.artist,
                1 => &mut t.title,
                2 => &mut a.name,
                3 => &mut a.year,
                4 => &mut a.genre,
                5 => &mut t.number,
                6 => &mut t.disc,
                7 => &mut a.artist,
                8 => &mut a.copyright,
                9 => &mut a.label,
                _ => &mut a.catalog,
            };
            *dst = v.to_owned();
        }
    }
    Ok((a, tracks))
}
pub(super) fn high_res(a: &Album) -> Result<Reply> {
    let mut high = a.clone();
    high.cover = a
        .cover
        .replace("600x600bb", "3000x3000bb")
        .replace("/front-500", "/front");
    high.group.clear();
    if high.cover != a.cover {
        if let Ok(Reply::Art(bytes)) = art(&high) {
            if image::ImageReader::new(std::io::Cursor::new(&bytes))
                .with_guessed_format()?
                .into_dimensions()
                .is_ok_and(|(w, h)| w.max(h) > 600 && w.max(h) <= 8000)
            {
                return Ok(Reply::Art(bytes));
            }
        }
    }
    art(a)
}

pub(super) fn save_back(local: &[Song], bytes: &[u8]) -> Result<PathBuf> {
    let parent = local
        .first()
        .and_then(|s| s.path.parent())
        .context("Select a folder")?;
    ensure!(
        local.iter().all(|s| s.path.parent() == Some(parent)),
        "Choose tracks in one folder to export back artwork"
    );
    let name = match image::guess_format(bytes)? {
        image::ImageFormat::Jpeg => "Back.jpg",
        image::ImageFormat::Png => "Back.png",
        _ => anyhow::bail!("Expected JPEG or PNG"),
    };
    let path = parent.join(name);
    archive::export(&path, bytes)?;
    Ok(path)
}
#[test]
fn cache_separates_tokens_and_retries_errors() -> Result<()> {
    let key = "test cache";
    assert!(cached(key, "one", || anyhow::bail!("offline")).is_err());
    cached(key, "one", || Ok(Reply::Albums(vec![Album::default()])))?;
    let Reply::Albums(a) = cached(key, "one", || panic!("cache miss"))? else {
        panic!()
    };
    assert_eq!(a.len(), 1);
    assert!(cached(key, "two", || anyhow::bail!("different account")).is_err());
    Ok(())
}
#[test]
fn mix_edition_fields_by_disc_and_track() -> Result<()> {
    let make = |id: &str| Release {
        album: Album {
            id: id.into(),
            label: id.into(),
            ..Default::default()
        },
        tracks: vec!["1", "2"]
            .into_iter()
            .map(|disc| Track {
                disc: disc.into(),
                number: "1".into(),
                artist: id.into(),
                title: format!("{id}{disc}"),
                seconds: None,
            })
            .collect(),
        failed: false,
    };
    let base = make("a");
    let mut rows = [make("b")];
    rows[0].tracks.reverse();
    let mut fields = [false; 11];
    fields[1] = true;
    fields[9] = true;
    let sources = std::array::from_fn(|_| Some("b".to_string()));
    let (a, t) = merge(&base, &rows, &fields, &sources)?;
    assert_eq!(a.label, "b");
    assert_eq!(t[0].title, "b1");
    assert_eq!(t[1].artist, "a");
    rows[0].tracks[0].disc = "1".into();
    assert!(merge(&base, &rows, &fields, &sources).is_err());
    assert!(merge(&base, &rows, &[false; 11], &sources).is_ok());
    Ok(())
}
#[test]
#[ignore]
fn live_combined() -> Result<()> {
    let qs = vec![
        ("Abbey Road".into(), String::new(), Provider::Apple),
        (
            "release:\"Abbey Road\"".into(),
            String::new(),
            Provider::MusicBrainz,
        ),
    ];
    for _ in 0..2 {
        let start = Instant::now();
        let Reply::Combined(rows, _, warning) = search(qs.clone(), 0, String::new())? else {
            panic!()
        };
        eprintln!(
            "Combined {} rows in {:?} {warning}",
            rows.len(),
            start.elapsed()
        );
        ensure!(
            rows.iter().any(|a| provider_name(a) == "iTunes")
                && rows.iter().any(|a| provider_name(a) == "MusicBrainz"),
            "Missing provider: {warning}"
        );
    }
    Ok(())
}
