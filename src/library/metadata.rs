use super::*;
use id3::{frame, TagLike, Version};
const N: usize = 82;
pub const LABEL: [&str; N] = [
    "Artist",
    "Title",
    "Album",
    "Year",
    "Genre",
    "Track",
    "Disc",
    "Album artist",
    "Composer",
    "Comment",
    "Lyrics",
    "BPM",
    "Conductor",
    "Orig. artist",
    "Copyright",
    "URL",
    "Encoded by",
    "Rating",
    "Mood",
    "Compilation",
    "Lyricist",
    "Orig. lyricist",
    "Label",
    "Remixed by",
    "Radio station",
    "File webpage",
    "Artist webpage",
    "Audio source",
    "Radio webpage",
    "Buy CD",
    "ISRC",
    "Catalog #",
    "Initial key",
    "Grouping",
    "Subtitle",
    "Release time",
    "Podcast",
    "Podcast category",
    "Podcast description",
    "Podcast ID",
    "Podcast URL",
    "Music/video kind",
    "Show title",
    "Episode ID",
    "Season number",
    "Episode number",
    "Sort title",
    "Sort artist",
    "Sort album artist",
    "Sort album",
    "Sort composer",
    "Sort show",
    "Encoding time",
    "Delay (ms)",
    "Original release",
    "Tagging time",
    "File type",
    "Involved people",
    "Language",
    "Length (ms)",
    "Musician credits",
    "Media",
    "Original album",
    "Original filename",
    "Owner",
    "Produced notice",
    "Station owner",
    "Encoder settings",
    "Disc subtitle",
    "Copyright URL",
    "Payment URL",
    "Publisher URL",
    "Custom notes",
    "Track gain",
    "Track peak",
    "Album gain",
    "Album peak",
    "Work",
    "Movement",
    "Movement number",
    "Movement total",
    "Soloist",
];
pub const IDS: [&str; N] = [
    "TPE1",
    "TIT2",
    "TALB",
    "TDRC",
    "TCON",
    "TRCK",
    "TPOS",
    "TPE2",
    "TCOM",
    "COMM",
    "USLT",
    "TBPM",
    "TPE3",
    "TOPE",
    "TCOP",
    "WXXX",
    "TENC",
    "POPM",
    "TMOO",
    "TCMP",
    "TEXT",
    "TOLY",
    "TPUB",
    "TPE4",
    "TRSN",
    "WOAF",
    "WOAR",
    "WOAS",
    "WORS",
    "WCOM",
    "TSRC",
    ":CATALOGNUMBER",
    "TKEY",
    "TIT1",
    "TIT3",
    "TDRL",
    ":PODCAST",
    ":PODCASTCATEGORY",
    ":PODCASTDESCRIPTION",
    ":PODCASTID",
    ":PODCASTURL",
    ":MEDIAKIND",
    ":SHOW",
    ":EPISODEID",
    ":SEASONNUMBER",
    ":EPISODENUMBER",
    "TSOT",
    "TSOP",
    "TSO2",
    "TSOA",
    "TSOC",
    ":SHOWSORT",
    "TDEN",
    "TDLY",
    "TDOR",
    "TDTG",
    "TFLT",
    "TIPL",
    "TLAN",
    "TLEN",
    "TMCL",
    "TMED",
    "TOAL",
    "TOFN",
    "TOWN",
    "TPRO",
    "TRSO",
    "TSSE",
    "TSST",
    "WCOP",
    "WPAY",
    "WPUB",
    ":NOTES",
    ":REPLAYGAIN_TRACK_GAIN",
    ":REPLAYGAIN_TRACK_PEAK",
    ":REPLAYGAIN_ALBUM_GAIN",
    ":REPLAYGAIN_ALBUM_PEAK",
    ":WORK",
    ":MOVEMENT",
    ":MOVEMENTNUMBER",
    ":MOVEMENTTOTAL",
    ":SOLOIST",
];
#[derive(Clone, Debug, PartialEq)]
pub struct Slots<T>([T; N]);
impl<T: Default> Default for Slots<T> {
    fn default() -> Self {
        Self(std::array::from_fn(|_| T::default()))
    }
}
impl<T> std::ops::Deref for Slots<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.0
    }
}
impl<T> std::ops::DerefMut for Slots<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.0
    }
}
pub type Fields = Slots<String>;
pub fn mp3(p: &Path) -> bool {
    p.extension().is_some_and(|s| s.eq_ignore_ascii_case("mp3"))
}
pub fn field_key(i: usize) -> Option<ItemKey> {
    Some(match IDS[i] {
        "TRCK" => TrackNumber,
        "TPOS" => DiscNumber,
        "TSSE" => EncoderSettings,
        "USLT" => Lyrics,
        "TBPM" => Bpm,
        ":REPLAYGAIN_TRACK_GAIN" => ReplayGainTrackGain,
        ":REPLAYGAIN_TRACK_PEAK" => ReplayGainTrackPeak,
        ":REPLAYGAIN_ALBUM_GAIN" => ReplayGainAlbumGain,
        ":REPLAYGAIN_ALBUM_PEAK" => ReplayGainAlbumPeak,
        "TDRC" => RecordingDate,
        "COMM" => Comment,
        ":PODCAST" => FlagPodcast,
        ":PODCASTCATEGORY" => PodcastSeriesCategory,
        ":PODCASTDESCRIPTION" => PodcastDescription,
        ":PODCASTID" => PodcastGlobalUniqueId,
        ":PODCASTURL" => PodcastUrl,
        ":SHOW" => ShowName,
        ":SHOWSORT" => ShowNameSortOrder,
        id => ItemKey::from_key(TagType::Id3v2, id)?,
    })
}
fn vorbis_key(i: usize) -> &'static str {
    match IDS[i] {
        "POPM" => "RATING",
        "WXXX" => "URL",
        "TIT1" => "GROUPING",
        "TSO2" => "ALBUMARTISTSORT",
        "TSOC" => "COMPOSERSORT",
        id => field_key(i)
            .and_then(|k| k.map_key(TagType::VorbisComments))
            .unwrap_or(id.trim_start_matches(':')),
    }
}
use lofty::ogg::{tag::VorbisComments, OggPictureStorage, OpusFile, SpeexFile, VorbisFile};
fn native_comments(p: &Path) -> Result<VorbisComments> {
    let mut f = fs::File::open(p)?;
    let opts = lofty::config::ParseOptions::new()
        .read_properties(false)
        .implicit_conversions(false);
    use lofty::file::FileType;
    Ok(
        match lofty::probe::Probe::open(p)?.guess_file_type()?.file_type() {
            Some(FileType::Flac) => lofty::flac::FlacFile::read_from(&mut f, opts)?
                .vorbis_comments()
                .cloned()
                .unwrap_or_default(),
            Some(FileType::Opus) => OpusFile::read_from(&mut f, opts)?.vorbis_comments().clone(),
            Some(FileType::Speex) => SpeexFile::read_from(&mut f, opts)?
                .vorbis_comments()
                .clone(),
            _ => VorbisFile::read_from(&mut f, opts)?
                .vorbis_comments()
                .clone(),
        },
    )
}
pub fn write_vorbis(p: &Path, j: &Job, tag: Tag) -> Result<()> {
    let mut native = native_comments(p)?;
    native.remove_pictures();
    for picture in tag.pictures() {
        native.insert_picture(picture.clone(), None)?;
    }
    for i in 0..N {
        if j.tags[i] != j.song.tags[i] {
            let k = vorbis_key(i);
            let names: Vec<_> = native
                .items()
                .filter(|(name, _)| name.eq_ignore_ascii_case(k))
                .map(|(name, _)| name.to_owned())
                .collect();
            for name in names {
                native.remove(&name).for_each(drop);
            }
            if !j.tags[i].is_empty() {
                native.insert(k.into(), j.tags[i].clone());
            }
        }
    }
    native.save_to_path(p, WriteOptions::default())?;
    Ok(())
}
fn code(id: &'static str, v: Version) -> &'static str {
    if v == Version::Id3v23 {
        match id {
            "TDRC" => "TYER",
            "TDOR" => "TORY",
            "TIPL" => "IPLS",
            "TMOO" => ":MOOD",
            "TDRL" => ":RELEASETIME",
            "TDEN" => ":ENCODINGTIME",
            "TDTG" => ":TAGGINGTIME",
            "TMCL" => ":MUSICIANS",
            "TPRO" => ":PRODUCED",
            "TSST" => ":DISCSUBTITLE",
            _ => id,
        }
    } else {
        id
    }
}
fn load(p: &Path) -> Result<Option<id3::Tag>> {
    match id3::Tag::read_from_path(p) {
        Ok(t) => Ok(Some(t)),
        Err(e) if matches!(e.kind, id3::ErrorKind::NoTag) => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn mp3_value(t: &id3::Tag, id: &str) -> Option<String> {
    if let Some(name) = id.strip_prefix(':') {
        return t
            .extended_texts()
            .find(|x| {
                x.description == name
                    || (name.starts_with("REPLAYGAIN_") && x.description.eq_ignore_ascii_case(name))
            })
            .map(|x| x.value.clone());
    }
    let c = t.get(id)?.content();
    Some(match c {
        frame::Content::Text(s) | frame::Content::Link(s) => s.clone(),
        frame::Content::Comment(v) => v.text.clone(),
        frame::Content::Lyrics(v) => v.text.clone(),
        frame::Content::ExtendedLink(v) => v.link.clone(),
        frame::Content::Popularimeter(v) => v.rating.to_string(),
        frame::Content::InvolvedPeopleList(v) => v
            .items
            .iter()
            .map(|x| format!("{}={}", x.involvement, x.involvee))
            .collect::<Vec<_>>()
            .join("; "),
        _ => return None,
    })
}
pub fn read_fields(p: &Path, tag: Option<&Tag>) -> Result<Fields> {
    if mp3(p) {
        if let Some(t) = load(p)? {
            return Ok(Slots(std::array::from_fn(|i| {
                mp3_value(&t, code(IDS[i], t.version())).unwrap_or_default()
            })));
        }
    }
    let Some(t) = tag else {
        return Ok(Fields::default());
    };
    if t.tag_type() == TagType::VorbisComments {
        let v = native_comments(p)?;
        return Ok(Slots(std::array::from_fn(|i| {
            v.get(vorbis_key(i)).unwrap_or_default().into()
        })));
    }
    Ok(Slots(std::array::from_fn(|i| {
        field_key(i)
            .and_then(|k| t.get_string(k))
            .or_else(|| {
                if IDS[i] == "TSSE" {
                    t.get_string(EncoderSoftware)
                } else {
                    None
                }
            })
            .unwrap_or_default()
            .into()
    })))
}
pub fn write_mp3(
    p: &Path,
    j: &Job,
    cover: Option<&[u8]>,
    timed: Option<&[(u32, String)]>,
) -> Result<()> {
    use frame::{Content, Frame};
    let existing = load(p)?;
    let new = existing.is_none();
    let mut t = existing.unwrap_or_default();
    ensure!(
        t.version() != Version::Id3v22 || j.target.is_some(),
        "Choose an explicit conversion for ID3v2.2 in Tools"
    );
    let version = if let Some(v) = j.target {
        v
    } else if t.version() == Version::Id3v23 {
        Version::Id3v23
    } else {
        Version::Id3v24
    };
    for i in 0..N {
        let value = &j.tags[i];
        let id = code(IDS[i], version);
        let prior = code(IDS[i], t.version());
        if !new && value == &j.song.tags[i] && (id == prior || value.is_empty()) {
            continue;
        }
        if !new && id != prior {
            ensure!(mp3_value(&t, id).is_none(), "Conflicting frame {id}");
            if let Some(name) = prior.strip_prefix(':') {
                t.remove_extended_text(Some(name), None);
            } else {
                t.remove(prior);
            }
        }
        if let Some(name) = id.strip_prefix(':') {
            if name.starts_with("REPLAYGAIN_") {
                let names: Vec<_> = t
                    .extended_texts()
                    .filter(|x| x.description.eq_ignore_ascii_case(name))
                    .map(|x| x.description.clone())
                    .collect();
                for n in names {
                    t.remove_extended_text(Some(&n), None);
                }
            } else {
                t.remove_extended_text(Some(name), None);
            }
            if !value.is_empty() {
                t.add_frame(frame::ExtendedText {
                    description: name.into(),
                    value: value.clone(),
                });
            }
            continue;
        }
        let pos = t.frames().position(|f| f.id() == id);
        let old = pos.map(|n| t.frames_vec_mut().remove(n));
        if value.is_empty() {
            continue;
        }
        let mut c = old
            .as_ref()
            .map(|f| f.content().clone())
            .unwrap_or_else(|| match id {
                "COMM" => Content::Comment(frame::Comment {
                    lang: "eng".into(),
                    description: String::new(),
                    text: String::new(),
                }),
                "USLT" => Content::Lyrics(frame::Lyrics {
                    lang: "eng".into(),
                    description: String::new(),
                    text: String::new(),
                }),
                "WXXX" => Content::ExtendedLink(frame::ExtendedLink {
                    description: String::new(),
                    link: String::new(),
                }),
                "POPM" => Content::Popularimeter(frame::Popularimeter {
                    user: "GrooveTag".into(),
                    rating: 0,
                    counter: 0,
                }),
                "TIPL" | "IPLS" | "TMCL" => {
                    Content::InvolvedPeopleList(frame::InvolvedPeopleList { items: vec![] })
                }
                s if s.starts_with('W') => Content::Link(String::new()),
                _ => Content::Text(String::new()),
            });
        match &mut c {
            Content::Comment(x) => x.text = value.clone(),
            Content::Lyrics(x) => x.text = value.clone(),
            Content::ExtendedLink(x) => x.link = value.clone(),
            Content::Popularimeter(x) => {
                x.rating = value.parse().context("Rating must be 0–255")?
            }
            Content::Text(s) | Content::Link(s) => *s = value.clone(),
            Content::InvolvedPeopleList(x) => {
                x.items.clear();
                for pair in value.split(';') {
                    let (role, name) = pair
                        .trim()
                        .split_once('=')
                        .context("Use role=name; role=name")?;
                    x.items.push(frame::InvolvedPeopleListItem {
                        involvement: role.into(),
                        involvee: name.into(),
                    })
                }
            }
            _ => bail!("Unsupported content for {id}"),
        }
        t.frames_vec_mut().insert(0, Frame::with_content(id, c));
    }
    if let Some(bytes) = cover {
        t.remove_picture_by_type(frame::PictureType::CoverFront);
        if !bytes.is_empty() {
            let mime_type = match image::guess_format(bytes)? {
                image::ImageFormat::Jpeg => "image/jpeg",
                image::ImageFormat::Png => "image/png",
                _ => bail!("Use JPEG or PNG"),
            };
            t.add_frame(frame::Picture {
                mime_type: mime_type.into(),
                picture_type: frame::PictureType::CoverFront,
                description: String::new(),
                data: bytes.to_vec(),
            });
        }
    }
    if let Some(cues) = timed {
        if t.get("SYLT").is_some() {
            owned_lyrics(&t)?;
        }
        let plain = t.lyrics().cloned().collect::<Vec<_>>();
        t.remove("SYLT");
        t.add_frame(frame::SynchronisedLyrics {
            lang: "und".into(),
            description: "GrooveTag".into(),
            timestamp_format: frame::TimestampFormat::Ms,
            content_type: frame::SynchronisedLyricsType::Lyrics,
            content: cues.to_vec(),
        });
        write_checked_id3(&mut t, p, version)?;
        let saved = id3::Tag::read_from_path(p)?;
        ensure!(
            owned_lyrics(&saved)?.content == cues && saved.lyrics().eq(plain.iter()),
            "Timed or plain lyrics verification failed"
        );
        return Ok(());
    }
    write_checked_id3(&mut t, p, version)?;
    Ok(())
}

fn owned_lyrics(tag: &id3::Tag) -> Result<&frame::SynchronisedLyrics> {
    ensure!(
        tag.frames().filter(|f| f.id() == "SYLT").count() == 1,
        "Expected exactly one synchronized lyrics frame"
    );
    let f = tag
        .synchronised_lyrics()
        .next()
        .context("Unreadable synchronized lyrics")?;
    ensure!(
        f.timestamp_format == frame::TimestampFormat::Ms
            && f.content_type == frame::SynchronisedLyricsType::Lyrics
            && f.description == "GrooveTag"
            && f.lang == "und",
        "Preserving existing third-party SYLT. Save an LRC instead."
    );
    Ok(f)
}
pub fn timed_text(path: &Path) -> Result<String> {
    let tag = id3::Tag::read_from_path(path)?;
    Ok(owned_lyrics(&tag)?
        .content
        .iter()
        .map(|(ms, line)| {
            format!(
                "[{:02}:{:02}.{:03}]{}\n",
                ms / 60000,
                ms / 1000 % 60,
                ms % 1000,
                line
            )
        })
        .collect())
}

// id3 1.17 appends a trailing zero to SYLT that strict readers interpret as
// an incomplete extra cue. Encode through the last timestamp on every save.
fn write_checked_id3(tag: &mut id3::Tag, path: &Path, version: Version) -> Result<()> {
    let expected = tag.synchronised_lyrics().cloned().collect::<Vec<_>>();
    for f in tag.frames_vec_mut() {
        if let Some(lyrics) = f.content().synchronised_lyrics() {
            let mut raw = f.content().to_unknown()?.into_owned();
            raw.version = version;
            ensure!(raw.data.pop() == Some(0), "Unexpected SYLT encoding");
            if let Some((ms, _)) = lyrics.content.last() {
                ensure!(
                    raw.data.ends_with(&ms.to_be_bytes()),
                    "Incomplete SYLT timestamp"
                );
            }
            *f = frame::Frame::with_content("SYLT", frame::Content::Unknown(raw));
        }
    }
    tag.write_to_path(path, version)?;
    if !expected.is_empty() {
        ensure!(
            id3::Tag::read_from_path(path)?
                .synchronised_lyrics()
                .eq(expected.iter()),
            "Synchronized lyrics changed during save"
        );
    }
    Ok(())
}
