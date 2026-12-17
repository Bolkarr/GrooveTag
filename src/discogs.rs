use super::*;
use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};
fn names(v: &Value) -> String {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["name"].as_str())
        .collect::<Vec<_>>()
        .join(", ")
}
fn first(v: &Value) -> String {
    v[0].as_str().unwrap_or_default().to_string()
}
fn album(v: &Value) -> Result<Album> {
    let id = v["id"].as_u64().context("Missing Discogs release ID")?;
    let title = v["title"].as_str().context("Missing release title")?;
    let (artist, name) = if v["artists"].is_array() {
        (names(&v["artists"]), title)
    } else {
        let (a, n) = title.split_once(" - ").unwrap_or(("", title));
        (a.into(), n)
    };
    let label = if v["labels"].is_array() {
        names(&v["labels"])
    } else {
        first(&v["label"])
    };
    let catalog = v["catno"]
        .as_str()
        .or_else(|| v["labels"][0]["catno"].as_str())
        .unwrap_or_default();
    let master = v["type"] == "master" || v["main_release"].is_number();
    let kind = if master { "master" } else { "release" };
    Ok(Album {
        id: if master {
            format!("d:m:{id}")
        } else {
            format!("d:{id}")
        },
        link: format!("https://www.discogs.com/{kind}/{id}"),
        name: name.into(),
        artist,
        year: v["year"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| v["year"].as_u64().filter(|y| *y > 0).map(|y| y.to_string()))
            .unwrap_or_default(),
        label,
        catalog: catalog.to_owned(),
        genre: if v["genre"].is_array() {
            first(&v["genre"])
        } else {
            first(&v["genres"])
        },
        info: format!("{} • {catalog}", v["country"].as_str().unwrap_or_default()),
        cover: v["cover_image"]
            .as_str()
            .or_else(|| v["images"][0]["uri"].as_str())
            .unwrap_or_default()
            .into(),
        ..Default::default()
    })
}
fn parse_tracks(v: &Value) -> Result<Vec<Track>> {
    let mut tracks = vec![];
    for t in v["tracklist"].as_array().context("Missing track list")? {
        if t["type_"] == "heading" {
            continue;
        }
        let title = t["title"].as_str().unwrap_or_default().trim();
        if title.is_empty() {
            continue;
        }
        let pos = t["position"].as_str().unwrap_or_default();
        let (disc, n) = pos.split_once('-').unwrap_or(("", pos));
        let num = |s: &str| {
            s.parse::<u32>()
                .ok()
                .filter(|v| *v > 0)
                .map(|n| n.to_string())
                .unwrap_or_default()
        };
        let seconds = t["duration"]
            .as_str()
            .filter(|s| !s.is_empty())
            .and_then(|s| {
                s.split(':')
                    .try_fold(0u64, |a, n| a.checked_mul(60)?.checked_add(n.parse().ok()?))
            });
        let artist = names(&t["artists"]);
        tracks.push(Track {
            title: title.into(),
            artist: if artist.is_empty() {
                names(&v["artists"])
            } else {
                artist
            },
            disc: num(disc),
            number: num(n),
            seconds,
        });
    }
    ensure!(!tracks.is_empty(), "Empty Discogs track list");
    Ok(tracks)
}
fn request(endpoint: &str, token: &str, params: &[(&str, &str)]) -> Result<Value> {
    let token = token.trim();
    ensure!(
        !token.is_empty()
            && token
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c)),
        "Enter your Discogs personal token"
    );
    static LIMIT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    let _guard = online::pace(&LIMIT, 1050);
    let mut cmd = Command::new("curl");
    cmd.args([
        "-q",
        "-fsS",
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
        "-H",
        "@-",
        "-G",
    ]);
    for (k, v) in params {
        if !v.is_empty() {
            cmd.arg("--data-urlencode").arg(format!("{k}={v}"));
        }
    }
    let mut child = cmd
        .arg(format!("https://api.discogs.com/{endpoint}"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    writeln!(
        child.stdin.take().unwrap(),
        "Authorization: Discogs token={token}"
    )?;
    let out = child.wait_with_output()?;
    ensure!(
        out.status.success(),
        "Discogs unavailable • check token, release ID and rate limit"
    );
    Ok(serde_json::from_slice(&out.stdout)?)
}
fn detail(id: &str, token: &str) -> Result<Value> {
    let (endpoint, id) = if let Some(master) = id.strip_prefix("m:") {
        ("masters", master)
    } else {
        ("releases", id)
    };
    let id = id
        .parse::<u64>()
        .context("Use a numeric Discogs release ID")?;
    request(&format!("{endpoint}/{id}"), token, &[])
}
pub fn search(token: &str, query: &str, year: &str, offset: usize) -> Result<Reply> {
    if let Some(id) = query.strip_prefix("r:") {
        return Ok(Reply::Albums(vec![album(&detail(id.trim(), token)?)?]));
    }
    let (kind, query) = if let Some(q) = query.strip_prefix("master:") {
        ("master", q)
    } else {
        ("release", query)
    };
    let page = (offset / 12 + 1).to_string();
    let v = request(
        "database/search",
        token,
        &[
            ("q", query),
            ("year", year),
            ("type", kind),
            ("page", &page),
            ("per_page", "12"),
        ],
    )?;
    let list = v["results"]
        .as_array()
        .context("Missing Discogs results")?
        .iter()
        .map(album)
        .collect::<Result<Vec<_>>>()?;
    ensure!(!list.is_empty(), "No Discogs releases found");
    Ok(Reply::Albums(list))
}
pub fn tracks(id: &str, token: &str) -> Result<Reply> {
    Ok(Reply::Tracks(parse_tracks(&detail(id, token)?)?))
}
#[test]
fn discogs_fields() -> Result<()> {
    let v = serde_json::json!({"id":123,"artists":[{"name":"Å"}],"title":"Love - Live","labels":[{"name":"X","catno":"LP1"}],"year":2020,"tracklist":[{"type_":"heading"},{"title":"Song","position":"2-03","duration":"4:07"},{"title":"Side","position":"B1","artists":[{"name":"Guest"}]}]});
    let a = album(&v)?;
    assert_eq!(a.name, "Love - Live");
    assert_eq!(a.artist, "Å");
    assert_eq!(a.year, "2020");
    assert!(a.info.contains("LP1"));
    let t = parse_tracks(&v)?;
    assert_eq!(t.len(), 2);
    assert_eq!(t[0].seconds, Some(247));
    assert_eq!(t[0].disc, "2");
    assert_eq!(t[0].number, "3");
    assert_eq!(t[1].artist, "Guest");
    assert_eq!(t[1].number, "");
    let s = album(
        &serde_json::json!({"id":55,"title":"Artist - Album","label":["Label"],"genre":["Jazz"]}),
    )?;
    assert_eq!(s.name, "Album");
    assert_eq!(s.genre, "Jazz");
    let m = album(&serde_json::json!({"id":66,"title":"Artist - Album","type":"master"}))?;
    assert_eq!(m.id, "d:m:66");
    assert_eq!(m.link, "https://www.discogs.com/master/66");
    Ok(())
}
