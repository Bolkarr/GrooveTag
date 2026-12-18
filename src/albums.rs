mod disc;
use super::*;
use lofty::prelude::{Accessor, TaggedFileExt};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Art {
    thumb: [u8; 64],
    detail: u32,
    size: [u32; 2],
    hash: [u8; 32],
    bytes: usize,
}
impl Art {
    fn parse(b: &[u8]) -> Result<Self> {
        let img = decode_cover(b)?;
        let gray = img
            .resize_exact(96, 96, image::imageops::FilterType::Triangle)
            .to_luma8();
        let detail = detail_score(gray.as_raw());
        Ok(Self {
            detail,
            thumb: img
                .resize_exact(8, 8, image::imageops::FilterType::Triangle)
                .to_luma8()
                .into_raw()
                .try_into()
                .unwrap(),
            size: [img.width(), img.height()],
            hash: Sha256::digest(b).into(),
            bytes: b.len(),
        })
    }
    fn label(self) -> String {
        format!(
            "{}×{} • {} KB",
            self.size[0],
            self.size[1],
            self.bytes.div_ceil(1024)
        )
    }
}
// Mean absolute horizontal and vertical edge contrast on a fixed-size thumbnail.
fn detail_score(gray: &[u8]) -> u32 {
    gray.iter()
        .enumerate()
        .skip(96)
        .filter(|(i, _)| i % 96 != 0)
        .map(|(i, &v)| v.abs_diff(gray[i - 96]) as u32 + v.abs_diff(gray[i - 1]) as u32)
        .sum::<u32>()
        / (95 * 95 * 2)
}
struct Row {
    spellings: Vec<(usize, String)>,
    lyrics: String,
    song: Song,
    art: Option<Art>,
    issues: Vec<String>,
    track: Option<u32>,
    disc: u32,
    tracks: Option<u32>,
    discs: Option<u32>,
}
struct Album {
    dir: PathBuf,
    title: String,
    rows: Vec<Row>,
    warnings: Vec<String>,
}
fn number(s: &str) -> (Option<u32>, Option<u32>) {
    let mut parts = s.split('/');
    let mut next = || parts.next()?.trim().parse::<u32>().ok().filter(|&v| v > 0);
    (next(), next())
}
fn inspect(song: Song) -> Row {
    let (track, tracks) = number(&song.tags[5]);
    let (disc, discs) = number(&song.tags[6]);
    let plain = !song.tags[10].trim().is_empty();
    let timed = song
        .path
        .with_extension("lrc")
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() > 0);
    let lyrics = match (plain, timed) {
        (true, true) => "Embedded + LRC",
        (true, false) => "Embedded",
        (false, true) => "LRC present",
        _ => "No plain lyrics or LRC",
    }
    .to_string();
    let mut r = Row {
        spellings: vec![],
        lyrics,
        song,
        art: None,
        issues: vec![],
        track,
        tracks,
        disc: disc.unwrap_or(1),
        discs,
    };
    for i in [0, 1, 2, 3, 7] {
        if r.song.tags[i].trim().is_empty() {
            r.issues.push(format!("Missing {}", LABEL[i]));
        }
    }
    if (0..LABEL.len()).any(|i| r.song.tags[i].contains('�')) {
        r.issues.push("Possible text encoding error".into());
    }
    if let Ok(file) = lofty::read_from_path(&r.song.path) {
        if let Some(t) = file.primary_tag().or_else(|| file.first_tag()) {
            r.tracks = r.tracks.or(t.track_total());
            r.discs = r.discs.or(t.disk_total());
        }
    } else {
        r.issues.push("Unreadable file".into());
    }
    if r.track.is_none() {
        r.issues.push("Missing or invalid track number".into());
    }
    if disc.is_none() && !r.song.tags[6].trim().is_empty() {
        r.issues.push("Invalid disc number".into());
    }
    if !plain && !timed {
        r.issues.push("No plain lyrics or LRC".into());
    }
    if r.song.bitrate > 0
        && r.song.bitrate < 160
        && r.song
            .path
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("mp3"))
    {
        r.issues.push("MP3 below 160 kbps".into());
    }
    if !r.song.art {
        r.issues.push("Missing artwork".into());
    } else if let Ok(a) = artwork(&r.song.path).and_then(|b| Art::parse(&b)) {
        if a.size[0].min(a.size[1]) < 500 {
            r.issues.push("Low resolution".into());
        }
        if a.detail < 3 {
            r.issues
                .push("Low edge detail • check for blur or minimal artwork".into());
        }
        if a.size[0].abs_diff(a.size[1]) > a.size[0].max(a.size[1]) / 5 {
            r.issues.push("Non-square cover".into());
        }
        r.art = Some(a);
    } else {
        r.issues.push("Unreadable artwork".into());
    }
    r
}
fn sequence(label: &str, numbers: &[u32], totals: BTreeSet<u32>, warnings: &mut Vec<String>) {
    if totals.len() > 1 {
        warnings.push(format!("Conflicting {label} totals"));
    }
    let mut seen = BTreeSet::new();
    for &n in numbers {
        if !seen.insert(n) {
            warnings.push(format!("Duplicate {label} {n}"));
        }
    }
    let high = seen.last().copied().unwrap_or_default();
    let total = totals.last().copied().unwrap_or(high);
    if high > total {
        warnings.push(format!("{label} exceeds total {total}"));
    }
    let missing: Vec<_> = (1..=total).filter(|n| !seen.contains(n)).take(21).collect();
    if !missing.is_empty() {
        warnings.push(format!(
            "Missing {label} numbers {missing:?}{}",
            if missing.len() > 20 {
                " (first 21)"
            } else {
                ""
            }
        ));
    }
}
impl Album {
    fn artist_jobs(&self) -> Vec<Job> {
        self.rows
            .iter()
            .filter(|r| r.song.selected && !r.spellings.is_empty())
            .map(|r| {
                let mut tags = r.song.tags.clone();
                for (i, v) in &r.spellings {
                    tags[*i] = v.clone();
                }
                Job {
                    dest: r.song.path.clone(),
                    song: r.song.clone(),
                    tags,
                    target: None,
                }
            })
            .collect()
    }
    fn audit(&mut self) {
        let mut discs = BTreeMap::<u32, Vec<&Row>>::new();
        for r in &self.rows {
            discs.entry(r.disc).or_default().push(r);
        }
        sequence(
            "disc",
            &discs.keys().copied().collect::<Vec<_>>(),
            self.rows.iter().filter_map(|r| r.discs).collect(),
            &mut self.warnings,
        );
        for (d, rows) in discs {
            sequence(
                &format!("disc {d} track"),
                &rows.iter().filter_map(|r| r.track).collect::<Vec<_>>(),
                rows.iter().filter_map(|r| r.tracks).collect(),
                &mut self.warnings,
            );
        }
        for i in [3, 7] {
            if self
                .rows
                .iter()
                .map(|r| r.song.tags[i].trim())
                .filter(|s| !s.is_empty())
                .collect::<HashSet<_>>()
                .len()
                > 1
            {
                self.warnings.push(format!("Mixed {} values", LABEL[i]));
            }
        }
        if self
            .rows
            .iter()
            .filter_map(|r| r.art.map(|a| a.hash))
            .collect::<HashSet<_>>()
            .len()
            > 1
        {
            self.warnings.push("Different embedded images".into());
            let mut covers = self.rows.iter().filter_map(|r| r.art);
            if let Some(first) = covers.next() {
                if covers.all(|a| {
                    a.thumb
                        .iter()
                        .zip(first.thumb)
                        .map(|(a, b)| a.abs_diff(b) as usize)
                        .sum::<usize>()
                        < 64 * 10
                }) {
                    if let Some((song, a)) = self
                        .rows
                        .iter()
                        .filter_map(|r| Some((&r.song, r.art?)))
                        .max_by_key(|(_, a)| (a.detail >= 3, a.size[0].min(a.size[1]), a.detail))
                    {
                        self.warnings.push(format!("Similar brightness patterns • inspect {} ({}, edge detail {}) as a cover candidate",song.path.file_name().unwrap_or_default().to_string_lossy(),a.label(),a.detail));
                    }
                }
            }
        }
    }
    fn jobs(&self, new: Art, improve: bool, entire: bool) -> Vec<Job> {
        self.rows
            .iter()
            .filter(|r| entire || r.song.selected)
            .filter(|r| {
                !r.song.art
                    || (improve
                        && r.art.is_some_and(|old| {
                            new.size[0] >= old.size[0]
                                && new.size[1] >= old.size[1]
                                && new.size != old.size
                        }))
            })
            .map(|r| Job {
                song: r.song.clone(),
                tags: r.song.tags.clone(),
                dest: r.song.path.clone(),
                target: None,
            })
            .collect()
    }
}
#[cfg(test)]
fn scan(files: Vec<Song>) -> Vec<Album> {
    audit_files(files, false, |_| true)
}
fn audit_files(files: Vec<Song>, combine: bool, progress: impl Fn(usize) -> bool) -> Vec<Album> {
    let mut names = BTreeMap::<String, BTreeMap<String, usize>>::new();
    for song in &files {
        for i in [0, 7] {
            let clean = song.tags[i]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if !clean.is_empty() {
                *names
                    .entry(clean.to_lowercase())
                    .or_default()
                    .entry(clean)
                    .or_default() += 1;
            }
        }
    }
    let preferred: BTreeMap<_, _> = names
        .into_iter()
        .filter_map(|(key, variants)| {
            let (name, n) = variants.iter().max_by_key(|(_, count)| **count)?;
            (variants.values().filter(|v| *v == n).count() == 1).then(|| (key, name.clone()))
        })
        .collect();
    let mut groups = BTreeMap::new();
    for (i, s) in files.into_iter().enumerate() {
        if !progress(i) {
            return vec![];
        }
        let mut dir = s.path.parent().unwrap_or(Path::new("")).to_owned();
        let inferred = if combine {
            matching::disc_folder(&s.path)
        } else {
            None
        };
        if inferred.is_some() {
            dir.pop();
        }
        let mut row = inspect(s);
        let s = &row.song;
        for i in [0, 7] {
            let value = &s.tags[i];
            let key = value
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            if let Some(name) = preferred.get(&key).filter(|v| *v != value) {
                row.spellings.push((i, name.clone()));
                row.issues
                    .push(format!("{} spelling • consider {}", LABEL[i], name));
            }
        }
        if let Some(d) = inferred {
            if s.tags[6].trim().is_empty() {
                row.disc = d;
            } else if row.disc != d {
                row.issues.push("Disc tag disagrees with folder".into());
            }
        }
        let title = s.tags[2].trim().to_owned();
        groups
            .entry((dir.clone(), title.to_lowercase()))
            .or_insert_with(|| Album {
                dir,
                title,
                rows: vec![],
                warnings: vec![],
            })
            .rows
            .push(row);
    }
    groups
        .into_values()
        .map(|mut a| {
            a.audit();
            a
        })
        .collect()
}
#[derive(Default)]
pub struct Panel {
    disc_pending: Option<disc::Check>,
    disc_notice: String,
    summary: String,
    combine: bool,
    pub open: bool,
    pub preview: bool,
    pub filter: Option<HashSet<PathBuf>>,
    pending: Option<Receiver<Vec<Album>>>,
    progress: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    albums: Vec<Album>,
    index: usize,
    path: String,
    source: Option<(Vec<u8>, TextureHandle)>,
    crop: [u32; 4],
    limit: u32,
    improve: bool,
    entire: bool,
    status: String,
}
impl Panel {
    pub fn receive_cover(&mut self, ctx: &eg::Context, bytes: Vec<u8>, limit: u32) {
        match texture(ctx, &bytes) {
            Ok(t) => {
                self.crop = [0; 4];
                self.source = Some((bytes, t));
                self.limit = limit;
                self.status = "Online cover ready".into();
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    pub fn start(&mut self, files: &[Song], root: &Path) {
        let combine = self.combine
            && !files
                .iter()
                .any(|s| s.path.parent() == Some(root) && matching::disc_folder(&s.path).is_some());
        let (tx, rx) = channel();
        *self = Self {
            open: true,
            combine,
            pending: Some(rx),
            filter: self.filter.take(),
            ..Default::default()
        };
        let files = files.to_vec();
        let progress = std::sync::Arc::downgrade(&self.progress);
        std::thread::spawn(move || {
            let _ = tx.send(audit_files(files, combine, |i| {
                progress.upgrade().is_some_and(|counter| {
                    counter.store(i, std::sync::atomic::Ordering::Relaxed);
                    true
                })
            }));
        });
    }
}
fn statistics(albums: &[Album]) -> String {
    let mut formats = BTreeMap::<String, usize>::new();
    let (mut count, mut art, mut lyrics, mut secs, mut bytes, mut flagged) =
        (0usize, 0usize, 0usize, 0u64, 0u64, 0usize);
    for r in albums.iter().flat_map(|a| &a.rows) {
        count += 1;
        art += usize::from(r.art.is_some());
        lyrics += usize::from(r.lyrics != "No plain lyrics or LRC");
        secs += r.song.secs;
        bytes += r.song.bytes;
        flagged += usize::from(!r.issues.is_empty());
        *formats
            .entry(
                r.song
                    .path
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_uppercase(),
            )
            .or_default() += 1;
    }
    let formats = formats
        .into_iter()
        .map(|(name, n)| format!("{name} {n}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("{count} tracks • {:.1} h • {:.2} GiB • {art} covers • {lyrics} lyrics or LRC • {flagged} flagged • {formats}",secs as f64/3600.,bytes as f64/1073741824.)
}
fn report(albums: &[Album], root: &Path) -> Result<String> {
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record([
        "File",
        "Album warnings",
        "Track warnings",
        "Artwork",
        "Lyrics",
        "kbps",
        "Seconds",
        "Bytes",
    ])?;
    for a in albums {
        for r in &a.rows {
            w.write_record([
                r.song.path.display().to_string(),
                a.warnings.join(" • "),
                r.issues.join(" • "),
                r.art.map(Art::label).unwrap_or_default(),
                r.lyrics.clone(),
                r.song.bitrate.to_string(),
                r.song.secs.to_string(),
                r.song.bytes.to_string(),
            ])?;
        }
    }
    let dest = root.join(format!(
        "GrooveTag-audit-{}.csv",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis()
    ));
    archive::export(&dest, &w.into_inner()?)?;
    Ok(format!("Saved {}", dest.display()))
}
fn crop_image(bytes: &[u8], [left, top, right, bottom]: [u32; 4]) -> Result<Vec<u8>> {
    let img = decode_cover(bytes)?;
    ensure!(
        left.saturating_add(right) < img.width() && top.saturating_add(bottom) < img.height(),
        "Crop removes entire image"
    );
    let (w, h) = (img.width() - left - right, img.height() - top - bottom);
    let mut out = std::io::Cursor::new(Vec::new());
    img.crop_imm(left, top, w, h)
        .write_to(&mut out, image::ImageFormat::Png)?;
    ensure!(
        Art::parse(out.get_ref())?.size == [w, h],
        "Crop verification failed"
    );
    Ok(out.into_inner())
}
fn local(path: &str) -> Result<Vec<u8>> {
    let m = fs::symlink_metadata(path)?;
    ensure!(
        m.is_file() && m.len() <= 32 * 1024 * 1024,
        "Choose a regular JPEG or PNG up to 32 MiB"
    );
    Ok(fs::read(path)?)
}
impl App {
    pub fn album_dialog(&mut self, ctx: &eg::Context) {
        let p = &mut self.albums;
        if !p.open || self.web.is_some() {
            return;
        }
        if let Some(rx) = &p.pending {
            ctx.request_repaint_after(std::time::Duration::from_millis(160));
            match rx.try_recv() {
                Ok(v) => {
                    p.summary = statistics(&v);
                    p.albums = v;
                    p.pending = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    p.pending = None;
                    p.status = "Scan interrupted".into();
                }
                _ => (),
            }
        }
        let mut search = None;
        let mut write = None;
        dialog(ctx, "albums", "Album audit and artwork".into(), |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Close").clicked() {
                    p.open = false;
                }
                if ui
                    .checkbox(&mut p.combine, "Combine CD / Disc folders")
                    .changed()
                {
                    p.start(&self.songs, &self.root);
                }
                if p.pending.is_some() {
                    ui.spinner();
                    ui.label(format!(
                        "Checking {} of {} files…",
                        p.progress.load(std::sync::atomic::Ordering::Relaxed) + 1,
                        self.songs.len()
                    ));
                } else if ui.button("Export CSV").clicked() {
                    p.status = report(&p.albums, &self.root).unwrap_or_else(|e| e.to_string());
                }
                ui.label(format!(
                    "{} albums • all loaded tracks grouped by folder and album",
                    p.albums.len()
                ));
            });
            ui.label(&p.status);
            if p.albums.is_empty() {
                return;
            }
            ui.add(Label::new(&p.summary).truncate())
                .on_hover_text(&p.summary);
            let prev = p.index;
            ComboBox::from_id_salt("audit_album")
                .width(610.)
                .selected_text(format!(
                    "{} • {}",
                    p.albums[p.index].title,
                    p.albums[p.index].dir.display()
                ))
                .show_ui(ui, |ui| {
                    for (i, a) in p.albums.iter().enumerate() {
                        ui.selectable_value(
                            &mut p.index,
                            i,
                            format!(
                                "{} • {} • {} flagged tracks • {} album warnings",
                                a.title,
                                a.dir.display(),
                                a.rows.iter().filter(|r| !r.issues.is_empty()).count(),
                                a.warnings.len()
                            ),
                        );
                    }
                });
            if prev != p.index {
                p.disc_pending = None;
                p.disc_notice.clear();
                p.source = None;
                p.status.clear();
                p.path.clear();
                p.improve = false;
                p.entire = false;
            }
            let a = &p.albums[p.index];
            disc::controls(ui, a, &mut p.disc_pending, &mut p.disc_notice);
            let mut show = None;
            ScrollArea::vertical()
                .id_salt("warnings")
                .max_height(86.)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
if a.rows.iter().any(|r|r.song.selected&&!r.spellings.is_empty()) && ui.button("Preview artist spellings").on_hover_text("Checked tracks in this album only. Compare case and spacing before applying.").clicked(){
let jobs=a.artist_jobs();
if self.cover.is_some(){p.status="Reset queued artwork first".into();}
else if let Err(e)=validate(&self.root,&jobs){p.status=e.to_string();}
else{self.jobs=jobs;p.preview=true;p.open=false;}
}
                        if ui.button("Show album").clicked() {
                            show = Some(None);
                        }
                        for issue in &a.warnings {
                            if ui.button(issue).clicked() {
                                show = Some(None);
                            }
                        }
                        for issue in a
                            .rows
                            .iter()
                            .flat_map(|r| &r.issues)
                            .collect::<BTreeSet<_>>()
                        {
                            if ui.button(issue).clicked() {
                                show = Some(Some(issue));
                            }
                        }
                    });
                });
            if let Some(issue) = show {
                p.filter = Some(
                    a.rows
                        .iter()
                        .filter(|r| issue.is_none_or(|s| r.issues.contains(s)))
                        .map(|r| r.song.path.clone())
                        .collect(),
                );
                self.filter.clear();
                self.browser.hide = false;
                p.open = false;
            }
            ui.label("Click a warning to filter the main list. Show All clears the filter. Checks stay unchanged.");
            ui.horizontal(|ui| {
                ui.label("Find cover");
                for (provider, name) in ["iTunes", "MusicBrainz", "Discogs"].iter().enumerate() {
                    if ui.button(*name).clicked() {
                        let tags = &a.rows[0].song.tags;
                        search = Some((
                            if tags[7].is_empty() {
                                tags[0].clone()
                            } else {
                                tags[7].clone()
                            },
                            a.title.clone(),
                            tags[3].chars().take(4).collect::<String>(),
                            provider,
                        ));
                    }
                }
            });
            let mut load = None;
            ScrollArea::both()
                .id_salt("auditrows")
                .max_height((ctx.screen_rect().height() * 0.33 - 65.).clamp(90., 245.))
                .show(ui, |ui| {
                    Grid::new("albumtracks").striped(true).show(ui, |ui| {
                        for h in [
                            "Disc",
                            "Track",
                            "File name",
                            "Embedded image",
                            "Lyrics",
                            "kbps",
                            "Findings",
                        ] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for r in &a.rows {
                            ui.label(r.disc.to_string());
                            ui.label(&r.song.tags[5]);
                            ui.label(
                                r.song
                                    .path
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy(),
                            );
                            if let Some(art) = r.art {
                                if ui
                                    .button(art.label())
                                    .on_hover_text("Use as cover source")
                                    .clicked()
                                {
                                    load = Some(artwork(&r.song.path));
                                }
                            } else {
                                ui.label("—");
                            }
                            ui.label(&r.lyrics);
                            ui.label(r.song.bitrate.to_string());
                            ui.label(r.issues.join(" • "));
                            ui.end_row();
                        }
                    });
                });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Cover source");
                ui.add(
                    TextEdit::singleline(&mut p.path)
                        .hint_text("JPEG or PNG path")
                        .desired_width(300.),
                );
                if ui.button("Load").clicked() {
                    load = Some(local(&p.path));
                }
                if ui.button("Folder cover").clicked() {
                    load = Some(fs::read_dir(&a.dir).map_err(anyhow::Error::from).and_then(
                        |entries| {
                            let mut files = entries
                                .flatten()
                                .map(|e| e.path())
                                .filter(|f| {
                                    let name = f
                                        .file_stem()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .to_lowercase();
                                    let ext = f
                                        .extension()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .to_lowercase();
                                    matches!(name.as_str(), "cover" | "folder" | "front")
                                        && matches!(ext.as_str(), "jpg" | "jpeg" | "png")
                                })
                                .collect::<Vec<_>>();
                            files.sort();
                            local(
                                files
                                    .first()
                                    .context("No folder cover found")?
                                    .to_str()
                                    .context("Invalid path")?,
                            )
                        },
                    ));
                }
                ui.label("Or click an embedded image size above.");
            });
            if let Some(data) = load {
                p.source = None;
                match data.and_then(|b| {
                    let tex = texture(ctx, &b)?;
                    Ok((b, tex))
                }) {
                    Ok(pair) => {
                        p.crop = [0; 4];
                        p.source = Some(pair);
                        p.status.clear();
                    }
                    Err(e) => p.status = e.to_string(),
                }
            }
            if let Some((bytes, _)) = &p.source {
                let mut crop = false;
                ui.horizontal_wrapped(|ui| {
                    ui.label("Trim pixels");
                    for (edge, value) in ["Left", "Top", "Right", "Bottom"].iter().zip(&mut p.crop)
                    {
                        ui.label(*edge);
                        ui.add(DragValue::new(value).range(0..=8192));
                    }
                    crop = ui.button("Crop preview").clicked();
                });
                if crop {
                    match crop_image(bytes, p.crop).and_then(|b| Ok((b.clone(), texture(ctx, &b)?)))
                    {
                        Ok(pair) => {
                            p.source = Some(pair);
                            p.crop = [0; 4];
                            p.status = "Cropped preview • reload source to reset".into();
                        }
                        Err(e) => p.status = e.to_string(),
                    }
                }
            }
            if let Some((bytes, tex)) = &p.source {
                let source_image = Image::new(tex).max_size(vec2(136., 136.));
                let mut save = false;
                let mut preview = false;
                let mut embed = false;
                ui.horizontal(|ui| {
                    ui.add(source_image);
                    ui.vertical(|ui| {
                        ui.label(tex.name());
                        ui.horizontal(|ui| {
                            ui.label("Max edge");
                            for n in [0, 500, 800, 1200] {
                                ui.selectable_value(
                                    &mut p.limit,
                                    n,
                                    if n == 0 {
                                        "Original".into()
                                    } else {
                                        format!("{n} px")
                                    },
                                );
                            }
                        });
                        ui.checkbox(
                            &mut p.improve,
                            "Also improve smaller covers without reducing either dimension",
                        );
                        ui.checkbox(&mut p.entire, "Include unchecked tracks in this album");
                        ui.label("Default fills missing artwork on checked tracks only.");
                        ui.horizontal(|ui| {
                            save = ui.button("Export cover to album folder").clicked();
                            preview = ui.button("Preview album changes").clicked();
                            embed = ui.button("Embed now").clicked();
                        });
                    });
                });
                if save || preview || embed {
                    let result = (|| -> Result<String> {
                        let data = web::resize(bytes, p.limit)?;
                        if save {
                            let ext = match image::guess_format(&data)? {
                                image::ImageFormat::Png => "png",
                                image::ImageFormat::Jpeg => "jpg",
                                _ => anyhow::bail!("Unsupported image"),
                            };
                            let dest = a.dir.join(format!("cover.{ext}"));
                            archive::export(&dest, &data)?;
                            return Ok(format!("Saved {}", dest.display()));
                        }
                        ensure!(self.cover.is_none(), "Reset queued artwork first");
                        let jobs = a.jobs(Art::parse(&data)?, p.improve, p.entire);
                        ensure!(
                            !jobs.is_empty(),
                            "No eligible tracks. Check files or enable album-wide changes."
                        );
                        validate(&self.root, &jobs)?;
                        if embed {
                            write = Some((jobs, data));
                            return Ok(String::new());
                        }
                        self.jobs = jobs;
                        self.cover = Some(data);
                        p.preview = true;
                        p.open = false;
                        Ok(String::new())
                    })();
                    p.status = result.unwrap_or_else(|e| e.to_string());
                }
            }
        });
        if write.is_some() {
            p.open = false;
        }
        if !p.open {
            p.disc_pending = None;
            p.source = None;
            p.albums.clear();
            p.pending = None;
            p.progress = Default::default();
        }
        if let Some((artist, title, year, provider)) = search {
            self.audit_search(artist, title, year, provider);
        }
        if let Some((jobs, bytes)) = write {
            self.jobs = jobs;
            self.cover = Some(bytes);
            let result = self.save();
            self.cover = None;
            self.handle(result);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(root: &Path) -> Result<Song> {
        let file = root.join("demo.flac");
        ensure!(
            std::process::Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=duration=0.25",
                    "-metadata",
                    "album=Demo",
                    "-metadata",
                    "track=1"
                ])
                .arg(&file)
                .status()?
                .success(),
            "fixture"
        );
        read(&file)
    }
    #[test]
    fn combine_only_disc_siblings() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut songs = vec![];
        for name in ["CD 1", "Disc 02", "Bonus"] {
            let dir = root.path().join(name);
            fs::create_dir(&dir)?;
            songs.push(fixture(&dir)?);
        }
        assert_eq!(scan(songs.clone()).len(), 3);
        let grouped = audit_files(songs, true, |_| true);
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].rows[1].disc, 2);
        assert!(grouped[0].rows[1].song.tags[6].is_empty());
        Ok(())
    }
    #[test]
    fn audit_window_and_cancel() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let song = fixture(dir.path())?;
        assert!(audit_files(vec![song.clone()], false, |_| false).is_empty());
        let ctx = eg::Context::default();
        let mut app = App::default();
        app.albums.open = true;
        app.albums.albums = scan(vec![song]);
        let mut buf = std::io::Cursor::new(vec![]);
        image::RgbImage::new(32, 32).write_to(&mut buf, image::ImageFormat::Png)?;
        let tex = texture(&ctx, buf.get_ref())?;
        app.albums.source = Some((buf.into_inner(), tex));
        let output = ctx.run(Default::default(), |ctx| app.album_dialog(ctx));
        assert!(!output.shapes.is_empty());
        Ok(())
    }
    #[test]
    fn artist_and_lyrics_summary() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut song = fixture(tmp.path())?;
        song.tags[0] = "  the   band  ".into();
        song.tags[7] = "The Band".into();
        song.selected = true;
        let mut other = song.clone();
        other.tags[0] = "The Band".into();
        other.selected = false;
        let a = scan(vec![song.clone(), other]);
        let j = a[0].artist_jobs();
        assert_eq!(j.len(), 1);
        assert_eq!(j[0].tags[0], "The Band");
        assert_eq!(j[0].song.tags[0], "  the   band  ");
        fs::write(song.path.with_extension("lrc"), "[00:00] Hello")?;
        assert!(statistics(&scan(vec![song])).contains("1 lyrics or LRC"));
        Ok(())
    }
    #[test]
    fn audit_sequence_and_filter() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut first = fixture(tmp.path())?;
        first.tags[3] = "2001".into();
        first.tags[5] = "1/4".into();
        first.tags[6] = "1/2".into();
        let mut second = first.clone();
        second.tags[3] = "2002".into();
        second.tags[5] = "3/5".into();
        let mut edition = first.clone();
        edition.path = tmp.path().join("deluxe/demo.flac");
        let mut app = App::default();
        app.songs = vec![first.clone(), second.clone(), second, edition.clone()];
        let albums = scan(app.songs.clone());
        assert_eq!(albums.len(), 2);
        let a = albums.iter().find(|a| a.rows.len() == 3).unwrap();
        let msg = a.warnings.join(";");
        for expected in [
            "Missing disc numbers [2]",
            "Conflicting disc 1 track totals",
            "Duplicate disc 1 track 3",
            "Missing disc 1 track numbers [2, 4, 5]",
            "Mixed Year",
        ] {
            assert!(msg.contains(expected), "{msg}");
        }
        app.albums.filter = Some(HashSet::from([edition.path]));
        assert_eq!(app.rows(), vec![3]);
        app.select_rows(4);
        assert_eq!(app.rows().len(), 4);
        report(&albums, tmp.path())?;
        Ok(())
    }
    #[test]
    fn album_cover_safety() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let mut song = fixture(root)?;
        let original = fs::read(&song.path)?;
        let mut buf = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(600, 480).write_to(&mut buf, image::ImageFormat::Png)?;
        let bytes = buf.into_inner();
        let full = Art::parse(&bytes)?;
        let cropped = crop_image(&bytes, [10, 20, 30, 40])?;
        let size = Art::parse(&bytes)?.size;
        assert_eq!(Art::parse(&cropped)?.size, [size[0] - 40, size[1] - 60]);
        assert!(crop_image(&bytes, [size[0], 0, 0, 0]).is_err());
        let small = web::resize(&bytes, 500)?;
        let reduced = Art::parse(&small)?;
        assert_eq!(reduced.size, [500, 400]);
        let a = scan(vec![song.clone()]).remove(0);
        assert!(a.jobs(full, false, false).is_empty());
        assert_eq!(a.jobs(full, false, true).len(), 1);
        song.selected = true;
        let a = scan(vec![song.clone()]).remove(0);
        let job = a.jobs(reduced, false, false).remove(0);
        let undo = apply(root, &job, Some(&small))?;
        let fresh = read(&song.path)?;
        let a = scan(vec![fresh]).remove(0);
        assert_eq!(a.rows[0].art, Some(reduced));
        assert!(a.rows[0].issues.iter().any(|s| s == "Low resolution"));
        assert!(a.jobs(full, false, true).is_empty());
        assert!(a.jobs(reduced, true, true).is_empty());
        assert!(a
            .jobs(
                Art {
                    size: [900, 300],
                    ..full
                },
                true,
                true
            )
            .is_empty());
        assert_eq!(a.jobs(full, true, true).len(), 1);
        undo.restore()?;
        assert_eq!(fs::read(song.path)?, original);
        Ok(())
    }
}
#[test]
fn artwork_detail() {
    assert_eq!(detail_score(&[80; 9216]), 0);
    assert!(
        detail_score(
            &(0..9216)
                .map(|i| if i % 2 == 0 { 0 } else { 255 })
                .collect::<Vec<_>>()
        ) > 100
    );
}
