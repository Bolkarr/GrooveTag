use anyhow::{ensure, Context, Result};
use serde_json::Value;
use std::{process::Command, thread, time::Duration};

#[derive(Clone, Debug, Default)]
pub struct Album {
    pub name: String,
    pub artist: String,
    pub year: String,
    pub id: String,
    pub group: String,
    pub cover: String,
    pub genre: String,
    pub info: String,
    pub label: String,
    pub catalog: String,
    pub copyright: String,
    pub count: Option<u64>,
    pub link: String,
}
#[derive(Clone, Debug)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub disc: String,
    pub number: String,
    pub seconds: Option<u64>,
}
#[derive(Clone)]
pub enum Reply {
    Combined(Vec<Album>, bool, String),
    Albums(Vec<Album>),
    Tracks(Vec<Track>),
    Art(Vec<u8>),
    Back(Vec<u8>),
}

pub(crate) fn fetch(url: &str, query: Option<&str>) -> Result<Vec<u8>> {
    // Keep each service serialized even if a previous search was stopped.
    static MB: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    static APPLE: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    let mb = url.starts_with("https://musicbrainz.org/");
    let mut guard = if mb {
        Some(pace(&MB, 1100))
    } else if url.starts_with("https://itunes.apple.com/") {
        Some(pace(&APPLE, 3050))
    } else {
        None
    };
    let mut cmd = Command::new("curl");
    cmd.args([
        "-q",
        "-fsSL",
        "--proto",
        "=https",
        "--max-time",
        "25",
        "--max-filesize",
        "12000000",
        "-A",
        concat!(
            "GrooveTag/",
            env!("CARGO_PKG_VERSION"),
            " (https://github.com/Bolkarr/GrooveTag)"
        ),
    ]);
    if mb {
        // curl backs off exponentially for transient failures and honors Retry-After.
        // Keep the HTTP status separate from provider JSON, even with localized curl errors.
        cmd.args([
            "--retry",
            "4",
            "--retry-max-time",
            "32",
            "--write-out",
            "%{http_code}",
        ]);
    }
    if let Some(q) = query {
        cmd.args(["-G", "--data-urlencode", q]);
    }
    let mut out = cmd
        .arg(url)
        .output()
        .context("Install curl for online searches")?;
    if mb {
        if let Some(t) = guard.as_deref_mut() {
            *t = Some(std::time::Instant::now());
        }
        musicbrainz_status(&mut out.stdout)?;
    }
    ensure!(
        out.status.success(),
        "{} • {}",
        url.split('/').nth(2).unwrap_or("Service"),
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(out.stdout)
}
fn musicbrainz_status(data: &mut Vec<u8>) -> Result<()> {
    let len = data
        .len()
        .checked_sub(3)
        .context("MusicBrainz returned no HTTP status")?;
    let code = data.split_off(len);
    if matches!(code.as_slice(), b"503" | b"502" | b"504" | b"429") {
        anyhow::bail!(
            "MusicBrainz unavailable (HTTP {}) after retries. Wait a minute and retry, or try iTunes or Discogs.",
            String::from_utf8_lossy(&code)
        );
    }
    Ok(())
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}
fn items(v: &Value) -> Result<&Vec<Value>> {
    v.as_array().context("Missing results")
}
fn credit(v: &Value) -> String {
    v["artist-credit"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| text(&a["name"]) + &text(&a["joinphrase"]))
        .collect()
}
fn year(v: &Value) -> String {
    text(v).chars().take(4).collect()
}
#[cfg(test)]
pub fn search(q: &str, apple: bool) -> Result<Reply> {
    search_page(q, apple, 0)
}
pub fn search_page(q: &str, apple: bool, offset: usize) -> Result<Reply> {
    let data = if apple {
        fetch(
            &format!("https://itunes.apple.com/search?entity=album&limit=12&offset={offset}"),
            Some(&format!("term={q}")),
        )?
    } else {
        fetch(
            &format!("https://musicbrainz.org/ws/2/release/?fmt=json&limit=12&offset={offset}"),
            Some(&format!("query={q}")),
        )?
    };
    parse_albums(&data, apple)
}
fn parse_albums(data: &[u8], apple: bool) -> Result<Reply> {
    let json: Value = serde_json::from_slice(data)?;
    let mut albums = vec![];
    for a in items(&json[if apple { "results" } else { "releases" }])? {
        let album = if apple {
            Album {
                group: String::new(),
                name: text(&a["collectionName"]),
                artist: text(&a["artistName"]),
                year: year(&a["releaseDate"]),
                id: a["collectionId"]
                    .as_u64()
                    .context("Bad album ID")?
                    .to_string(),
                cover: text(&a["artworkUrl100"]).replace("100x100bb", "600x600bb"),
                genre: text(&a["primaryGenreName"]),
                count: a["trackCount"].as_u64(),
                link: format!("https://music.apple.com/album/{}", a["collectionId"]),
                copyright: text(&a["copyright"]),
                label: String::new(),
                catalog: String::new(),
                info: text(&a["country"]),
            }
        } else {
            let id = text(&a["id"]);
            ensure!(
                id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-'),
                "Bad release ID"
            );
            Album {
                group: text(&a["release-group"]["id"]),
                name: text(&a["title"]),
                artist: credit(a),
                year: year(&a["date"]),
                cover: format!("https://coverartarchive.org/release/{id}/front-500"),
                link: format!("https://musicbrainz.org/release/{id}"),
                catalog: text(&a["label-info"][0]["catalog-number"]),
                label: a["label-info"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|x| x["label"]["name"].as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                count: a["track-count"].as_u64(),
                id,
                info: format!(
                    "{} • {} • {} • {} • {}",
                    text(&a["country"]),
                    text(&a["media"][0]["format"]),
                    text(&a["label-info"][0]["catalog-number"]),
                    text(&a["barcode"]),
                    text(&a["disambiguation"])
                ),
                ..Default::default()
            }
        };
        albums.push(album);
    }
    ensure!(!albums.is_empty(), "No releases found");
    Ok(Reply::Albums(albums))
}
pub fn tracks(a: &Album) -> Result<Reply> {
    let mut tracks = vec![];
    if a.id.contains('-') {
        let v: Value = serde_json::from_slice(&fetch(
            &format!(
                "https://musicbrainz.org/ws/2/release/{}?inc=recordings+artist-credits&fmt=json",
                a.id
            ),
            None,
        )?)?;
        for d in items(&v["media"])? {
            for t in items(&d["tracks"])? {
                let mut artist = credit(t);
                if artist.is_empty() {
                    artist = credit(&t["recording"]);
                }
                tracks.push(Track {
                    title: text(&t["title"]),
                    artist,
                    disc: d["position"].to_string(),
                    seconds: t["length"].as_u64().map(|ms| (ms + 500) / 1000),
                    number: t["position"].to_string(),
                });
            }
        }
    } else {
        let v: Value = serde_json::from_slice(&fetch(
            &format!(
                "https://itunes.apple.com/lookup?id={}&entity=song&limit=200",
                a.id
            ),
            None,
        )?)?;
        for t in items(&v["results"])? {
            if t["wrapperType"] == "track" && t["collectionId"].to_string() == a.id {
                tracks.push(Track {
                    title: text(&t["trackName"]),
                    artist: text(&t["artistName"]),
                    disc: t["discNumber"].to_string(),
                    seconds: t["trackTimeMillis"].as_u64().map(|ms| (ms + 500) / 1000),
                    number: t["trackNumber"].to_string(),
                });
            }
        }
    }
    ensure!(!tracks.is_empty(), "No tracks available");
    Ok(Reply::Tracks(tracks))
}
pub fn art(a: &Album) -> Result<Reply> {
    let host = a
        .cover
        .strip_prefix("https://")
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("");
    ensure!(
        host.ends_with(".mzstatic.com") || host == "coverartarchive.org" || host == "i.discogs.com",
        "No supported artwork URL"
    );
    let bytes = fetch(&a.cover, None).or_else(|e| {
        if a.group.len() == 36 && a.group.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
            fetch(
                &format!(
                    "https://coverartarchive.org/release-group/{}/front-500",
                    a.group
                ),
                None,
            )
        } else {
            Err(e)
        }
    })?;
    Ok(Reply::Art(bytes))
}

pub(crate) fn pace(
    lock: &'static std::sync::Mutex<Option<std::time::Instant>>,
    ms: u64,
) -> std::sync::MutexGuard<'static, Option<std::time::Instant>> {
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = *guard {
        thread::sleep(Duration::from_millis(ms).saturating_sub(t.elapsed()));
    }
    *guard = Some(std::time::Instant::now());
    guard
}

#[test]
fn provider_status() {
    let mut reply = b"{\"release\":123}200".to_vec();
    musicbrainz_status(&mut reply).unwrap();
    assert_eq!(reply, b"{\"release\":123}");
    for code in ["503", "429", "502", "504"] {
        let msg = musicbrainz_status(&mut code.as_bytes().to_vec())
            .unwrap_err()
            .to_string();
        assert!(msg.contains(code) && msg.contains("retry"));
    }
}
