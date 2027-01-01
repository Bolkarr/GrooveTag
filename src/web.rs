mod sources;
use super::*;
use std::collections::VecDeque;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Provider {
    #[default]
    MusicBrainz,
    Apple,
    Discogs,
    Combined,
}
#[derive(Default)]
struct Release {
    album: Album,
    tracks: Vec<Track>,
    failed: bool,
}
#[derive(Default)]
pub struct Web {
    artist: String,
    title: String,
    year: String,
    album_only: bool,
    provider: Provider,
    sources: [Option<String>; 11],
    high: bool,
    back: Option<(Vec<u8>, TextureHandle)>,
    retain: bool,
    groups: Vec<(PathBuf, Vec<Song>)>,
    group: usize,

    token: String,
    release_id: String,
    masters: bool,
    barcode: String,
    durations: Vec<u64>,
    selected: usize,
    seconds: u64,
    rows: Vec<Release>,
    choice: Option<usize>,
    queue: VecDeque<usize>,
    pending: Option<Receiver<Result<Reply>>>,
    more: bool,
    offset: usize,
    last: Option<(String, String, Provider)>,
    status: String,
    zoom: bool,
    picture: Option<(Vec<u8>, TextureHandle)>,
    use_art: bool,
    max_size: u32,
    local: Vec<Song>,
    current: usize,
    split: f32,
    side: f32,
    local_cover: Option<(PathBuf, Option<TextureHandle>)>,
    origin: Option<Pos2>,
    placed: bool,
    initial_size: Option<Vec2>,
    expanded: bool,
    fields: [bool; matching::IMPORT.len()],
    load_after: bool,
    mapping: matching::Mapping,
    skip: usize,
    audit: bool,
    review: Vec<Job>,
    staged: Option<Vec<u8>>,
    saving: bool,
    folder: bool,
    apply: bool,
    accept: bool,
    close: bool,
}
fn provider_name(a: &Album) -> &'static str {
    if a.id.starts_with("d:") {
        "Discogs"
    } else if a.id.contains('-') {
        "MusicBrainz"
    } else {
        "iTunes"
    }
}
fn arrow(ui: &mut Ui, up: bool, enabled: bool) -> Response {
    let r = ui.add_enabled(enabled, Button::new("").min_size(vec2(24., 20.)));
    let dy = if up { -5. } else { 5. };
    ui.painter().arrow(
        r.rect.center() - vec2(0., dy),
        vec2(0., dy * 2.),
        Stroke::new(1.6_f32, ui.style().interact(&r).fg_stroke.color),
    );
    r
}
fn art_cell(ui: &mut Ui, width: f32, t: Option<&TextureHandle>) {
    ui.allocate_ui_with_layout(vec2(width, 125.), Layout::top_down(Align::Center), |ui| {
        preview(ui, t, width.min(108.))
    });
}
fn cache_art(
    cache: &mut Option<(PathBuf, Option<TextureHandle>)>,
    song: Option<&Song>,
    ctx: &eg::Context,
) {
    if cache.as_ref().map(|v| &v.0) != song.map(|s| &s.path) {
        *cache = song.map(|s| {
            (
                s.path.clone(),
                if s.art {
                    artwork(&s.path).and_then(|v| texture(ctx, &v)).ok()
                } else {
                    None
                },
            )
        });
    }
}
fn comparison_cell(ui: &mut Ui, value: &str, width: f32, changed: bool) {
    let label = if value.is_empty() {
        RichText::new("—").weak()
    } else if changed {
        RichText::new(value.replace('℗', "(P)")).strong()
    } else {
        RichText::new(value.replace('℗', "(P)"))
    };
    ui.add_sized(
        [width, 20.],
        Label::new(label).halign(Align::Min).truncate(),
    )
    .on_hover_text(if value.is_empty() { "No value" } else { value });
}
fn difference(tracks: &[Track], local: &[u64]) -> Option<u64> {
    if tracks.len() != local.len() || local.len() < 2 {
        return None;
    }
    tracks.iter().zip(local).try_fold(0u64, |sum, (t, &secs)| {
        let n = t.seconds?;
        if n == 0 || secs == 0 {
            return None;
        }
        sum.checked_add(n.abs_diff(secs))
    })
}
fn time(s: u64) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}
fn duration(ts: &[Track]) -> String {
    if ts.is_empty() || ts.iter().any(|t| t.seconds.is_none()) {
        return String::new();
    }
    time(ts.iter().filter_map(|t| t.seconds).sum())
}
fn preview(ui: &mut Ui, tex: Option<&TextureHandle>, size: f32) {
    if let Some(t) = tex {
        ui.image((t.id(), t.size_vec2() * (size / t.size_vec2().max_elem())));
        ui.small(t.name());
    } else {
        ui.label("No cover");
    }
}
pub(crate) fn resize(bytes: &[u8], limit: u32) -> Result<Vec<u8>> {
    if limit == 0 {
        return Ok(bytes.to_vec());
    }
    let img = decode_cover(bytes)?;
    if img.width().max(img.height()) <= limit {
        return Ok(bytes.to_vec());
    }
    let mut out = std::io::Cursor::new(Vec::new());
    let resized = img.thumbnail(limit, limit);
    resized.write_to(&mut out, image::guess_format(bytes)?)?;
    let verified = decode_cover(out.get_ref())?;
    ensure!(
        verified.width() == resized.width() && verified.height() == resized.height(),
        "Resized image verification failed"
    );
    Ok(out.into_inner())
}
impl Web {
    fn group_albums(&mut self, focus: Option<&Path>) {
        let mut groups = std::collections::BTreeMap::<PathBuf, Vec<Song>>::new();
        for song in self.local.drain(..) {
            let mut parent = song.path.parent().unwrap_or(Path::new(""));
            if matching::disc_folder(&song.path).is_some() {
                parent = parent.parent().unwrap_or(parent);
            }
            groups.entry(parent.to_owned()).or_default().push(song);
        }
        if groups.len() < 2 {
            self.local = groups.into_values().next().unwrap_or_default();
            return;
        }
        self.groups = groups.into_iter().collect();
        let index = self
            .groups
            .iter()
            .position(|(_, songs)| songs.iter().any(|s| Some(s.path.as_path()) == focus))
            .unwrap_or(0);
        self.select_group(index);
    }
    fn select_group(&mut self, index: usize) {
        if !self.local.is_empty() {
            self.groups[self.group].1 = std::mem::take(&mut self.local);
        }
        self.local = std::mem::take(&mut self.groups[index].1);
        self.group = index;
        self.selected = self.local.len();
        self.durations = self.local.iter().map(|s| s.secs).collect();
        self.seconds = self.durations.iter().sum();
        let s = &self.local[0];
        self.artist = if s.tags[7].is_empty() {
            s.tags[0].clone()
        } else {
            s.tags[7].clone()
        };
        self.title = s.tags[2].clone();
        self.year = s.tags[3].chars().take(4).collect();
        self.rows.clear();
        self.choose(None);
        self.fields.fill(false);
        self.barcode.clear();
        self.release_id.clear();
        self.more = false;
        self.status = "Review one album folder at a time".into();
    }
    fn query(&self) -> (String, String, Provider) {
        self.query_for(self.provider)
    }
    fn query_for(&self, provider: Provider) -> (String, String, Provider) {
        let artist = if self.album_only {
            ""
        } else {
            self.artist.trim()
        };
        let title = self.title.trim();
        let year = self.year.trim().to_owned();
        let mut q = format!("{artist} {title}").trim().to_owned();
        if self.provider != Provider::Combined
            && provider == Provider::Discogs
            && !self.release_id.trim().is_empty()
        {
            return (
                format!(
                    "r:{}{}",
                    if self.masters { "m:" } else { "" },
                    self.release_id.trim()
                ),
                String::new(),
                provider,
            );
        }
        if self.provider != Provider::Combined
            && provider == Provider::Discogs
            && self.masters
            && !q.is_empty()
        {
            q = format!("master:{q}");
        }
        if self.provider != Provider::Combined
            && provider == Provider::MusicBrainz
            && !self.barcode.trim().is_empty()
        {
            return (
                format!("barcode:{}", self.barcode.trim()),
                String::new(),
                provider,
            );
        }
        if provider == Provider::MusicBrainz && !q.is_empty() {
            q = [
                ("artist", artist),
                ("release", title),
                ("date", year.as_str()),
            ]
            .into_iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| format!("{k}:\"{}\"", v.replace(['"', '\\'], " ")))
            .collect::<Vec<_>>()
            .join(" AND ");
        }
        (q, year, provider)
    }
    fn start(&mut self, task: impl FnOnce() -> Result<Reply> + Send + 'static) {
        let (tx, rx) = channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(task());
        });
    }
    fn find(&mut self, next: bool) {
        if self.provider == Provider::MusicBrainz
            && !self.barcode.trim().bytes().all(|b| b.is_ascii_digit())
        {
            self.status = "Use only digits in a barcode".into();
            return;
        }
        let query = self.query();
        if query.0.is_empty() {
            self.status = "Enter an artist or album".into();
            return;
        }
        if !query.1.is_empty()
            && (query.1.len() != 4 || !query.1.bytes().all(|b| b.is_ascii_digit()))
        {
            self.status = "Use a four-digit year or leave it blank".into();
            return;
        }
        if !next {
            self.rows.clear();
            self.choose(None);
            self.offset = 0;
        }
        self.more = false;
        self.last = Some(query.clone());
        let skip = self.offset;
        self.status = "Searching for releases…".into();
        let token = self.token.clone();
        let queries = if query.2 == Provider::Combined {
            let mut qs = vec![
                self.query_for(Provider::Apple),
                self.query_for(Provider::MusicBrainz),
            ];
            if !token.trim().is_empty() {
                qs.push(self.query_for(Provider::Discogs));
            }
            qs
        } else {
            vec![query]
        };
        self.start(move || sources::search(queries, skip, token));
    }
    fn rank(&mut self) {
        let chosen = self.choice.map(|i| self.rows[i].album.id.clone());
        self.rows.sort_by_key(|r| {
            let count = if r.tracks.is_empty() {
                r.album.count.unwrap_or(u64::MAX)
            } else {
                r.tracks.len() as u64
            };
            (
                count.abs_diff(self.selected as u64),
                difference(&r.tracks, &self.durations).unwrap_or(u64::MAX),
            )
        });
        self.choice = self
            .rows
            .iter()
            .position(|r| Some(&r.album.id) == chosen.as_ref());
        self.status="Sorted by track count then total absolute timing difference (Δ) in file order. Review before loading.".into();
    }
    fn choose(&mut self, index: Option<usize>) {
        if self.choice != index || index.is_none() {
            self.back = None;
            self.sources = Default::default();
            self.picture = None;
            self.use_art = false;
            self.choice = index;
            self.skip = 0;
            self.current = 0;
        }
    }
    fn stop(&mut self) {
        self.pending = None;
        self.queue.clear();
        self.load_after = false;
        self.status = "Stopped".into();
    }
    fn poll(&mut self, ctx: &eg::Context) {
        if let Some(rx) = &self.pending {
            let result = match rx.try_recv() {
                Ok(v) => v,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => Err(anyhow::anyhow!("Search worker stopped")),
            };
            self.pending = None;
            match result {
                Ok(reply @ (Reply::Albums(_) | Reply::Combined(..))) => {
                    let (albums, more, warning) = match reply {
                        Reply::Albums(a) => {
                            let more = a.len() >= 12;
                            self.offset += a.len();
                            (a, more, String::new())
                        }
                        Reply::Combined(a, m, w) => {
                            self.offset += 12;
                            (a, m, w)
                        }
                        _ => unreachable!(),
                    };
                    let year = &self.last.as_ref().unwrap().1;
                    self.more = more;
                    let mut albums = albums;
                    if self.selected > 1 {
                        albums.sort_by_key(|a| {
                            a.count
                                .map(|n| n.abs_diff(self.selected as u64))
                                .unwrap_or(u64::MAX)
                        });
                    }
                    for album in albums {
                        if (year.is_empty() || &album.year == year)
                            && !self.rows.iter().any(|r| r.album.id == album.id)
                        {
                            self.rows.push(Release {
                                album,
                                ..Default::default()
                            });
                        }
                    }
                    if self.choice.is_none() && !self.rows.is_empty() {
                        self.choose(Some(0));
                    }
                    self.status = if self.rows.is_empty() {
                        "No matches for this year on this page. Try another page or clear Year."
                            .into()
                    } else {
                        format!("{} releases • Select an edition", self.rows.len())
                    };
                    if !warning.is_empty() {
                        self.status += &format!(" • {warning}");
                    }
                }
                Ok(Reply::Tracks(list)) => {
                    if let Some(i) = self.queue.pop_front() {
                        self.rows[i].tracks = list;
                        self.rows[i].failed = false;
                        self.status = format!("{} tracks loaded", self.rows[i].tracks.len());
                        if self.load_after {
                            self.accept = true;
                            self.load_after = false;
                        }
                    }
                }
                Ok(Reply::Back(bytes)) => match texture(ctx, &bytes) {
                    Ok(tex) => {
                        self.back = Some((bytes, tex));
                        self.status = "Back cover ready for export only".into();
                    }
                    Err(e) => self.status = e.to_string(),
                },
                Ok(Reply::Art(bytes)) => match texture(ctx, &bytes) {
                    Ok(tex) => {
                        self.picture = Some((bytes, tex));
                        self.use_art = false;
                        self.status = if self.use_art {
                            "Cover selected".into()
                        } else {
                            "Cover ready • Select Embed cover to include it.".into()
                        };
                    }
                    Err(e) => self.status = e.to_string(),
                },
                Err(e) => {
                    if let Some(i) = self.queue.pop_front() {
                        self.rows[i].failed = true;
                    }
                    self.status = format!("{e:#}");
                    self.load_after = false;
                }
            }
        }
        if let Some(&i) = self.queue.front() {
            let album = self.rows[i].album.clone();
            self.status = format!("Loading {} • {} remaining", album.name, self.queue.len());
            let token = self.token.clone();
            self.start(move || sources::load(&album, &token));
        }
    }
    fn compare(&mut self, ui: &mut Ui, height: f32) {
        use eg::scroll_area::ScrollBarVisibility::AlwaysVisible;
        ui.spacing_mut().scroll = eg::style::ScrollStyle::solid();
        ui.set_min_size(vec2(ui.available_width(), height));
        let Some(index) = self.choice else {
            ui.label("Select a release, then load its tracks to compare tags.");
            return;
        };
        let (before, rest) = self.rows.split_at_mut(index);
        let (release, after) = rest.split_first_mut().unwrap();
        let alternatives: Vec<_> = before
            .iter()
            .chain(after.iter())
            .filter(|r| !r.tracks.is_empty())
            .collect();
        let tracks = &mut release.tracks;
        if tracks.is_empty() {
            if !self.audit {
                let local = self.local.first();
                cache_art(&mut self.local_cover, local, ui.ctx());
                ui.columns(2, |cols| {
                    cols[0].vertical_centered(|ui| {
                        ui.strong("Current file");
                        if let Some(s) = local {
                            ui.label(s.path.file_name().unwrap_or_default().to_string_lossy());
                        }
                        preview(
                            ui,
                            self.local_cover.as_ref().and_then(|v| v.1.as_ref()),
                            90.,
                        );
                    });
                    cols[1].vertical_centered(|ui| {
                        ui.strong("Online release");
                        preview(ui, self.picture.as_ref().map(|v| &v.1), 90.);
                    });
                });
            }
            ui.label("Choose Load selected album tracks to compare tags, or download artwork for a cover-only update.");
            return;
        }
        let n = tracks.len();
        self.current = self.current.min(n - 1);
        // Leave arrows to focused text fields, menus and the artwork dialog.
        let moved = !self.zoom
            && ui.is_enabled()
            && ui.memory(|m| m.focused().is_none())
            && ui.input_mut(|input| {
                let up = input.count_and_consume_key(Modifiers::NONE, Key::ArrowUp);
                let down = input.count_and_consume_key(Modifiers::NONE, Key::ArrowDown);
                self.current = self
                    .current
                    .saturating_sub(up)
                    .saturating_add(down)
                    .min(n - 1);
                up + down > 0
            });
        let full = ui.available_width();
        if self.side == 0. {
            self.side = 0.39;
        }
        let track_width = if self.audit {
            ui.available_width()
        } else {
            (full * self.side).clamp(185., (full - 390.).max(185.))
        };
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                vec2(track_width, height),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.strong(format!("Album tracks ({n}) • ↑ ↓ to compare"));
                    let mut swap = None;
                    ScrollArea::vertical()
                        .id_salt(("tracks", index))
                        .scroll_bar_visibility(AlwaysVisible)
                        .auto_shrink([false, false])
                        .max_height(height - 26.)
                        .show(ui, |ui| {
                            for (i, t) in tracks.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    if arrow(ui, true, i > 0)
                                        .on_hover_text("Move online track up in list order")
                                        .clicked()
                                    {
                                        swap = Some((i, i - 1));
                                    }
                                    if arrow(ui, false, i + 1 < n)
                                        .on_hover_text("Move online track down in list order")
                                        .clicked()
                                    {
                                        swap = Some((i, i + 1));
                                    }
                                    let text = format!(
                                        "{}.{}  {}  {}",
                                        t.disc,
                                        t.number,
                                        t.seconds.map(time).unwrap_or_default(),
                                        t.title
                                    );
                                    let row = ui.add(
                                        Button::new(&text).selected(self.current == i).truncate(),
                                    );
                                    if row.clicked() {
                                        self.current = i;
                                        row.surrender_focus();
                                    }
                                    if moved && self.current == i {
                                        row.scroll_to_me(None);
                                    }
                                });
                            }
                        });
                    if let Some((a, b)) = swap {
                        tracks.swap(a, b);
                        self.current = b;
                    }
                },
            );
            if self.audit {
                return;
            }
            let (rect, drag) = ui.allocate_exact_size(vec2(12., height), Sense::drag());
            let drag = drag.on_hover_cursor(CursorIcon::ResizeHorizontal);
            if drag.dragged() {
                self.side = ((track_width + drag.drag_delta().x) / full).clamp(0.1, 0.9);
            }
            ui.painter().vline(
                rect.center().x,
                rect.y_range(),
                ui.visuals().widgets.noninteractive.bg_stroke,
            );
            ui.painter().rect_filled(
                Rect::from_center_size(rect.center(), vec2(5., 60.)),
                2.,
                ui.visuals().text_color(),
            );
            ui.vertical(|ui| {
                let mut matches = self.local.iter().enumerate().filter(|(j, s)| {
                    self.mapping.index(s, *j, tracks, self.skip).ok() == Some(self.current)
                });
                let song = matches
                    .next()
                    .map(|(_, s)| s)
                    .filter(|_| matches.next().is_none());
                cache_art(&mut self.local_cover, song, ui.ctx());
                let filename = song
                    .and_then(|s| s.path.file_name())
                    .map(|s| s.to_string_lossy())
                    .unwrap_or("No unique local match".into());
                ui.add(Label::new(RichText::new(filename.as_ref()).strong()).truncate())
                    .on_hover_text(filename.as_ref());
                let t = &mut tracks[self.current];
                let column = ((ui.available_width() - 155.) / 2.).max(94.);
                ScrollArea::both()
                    .id_salt(("compare", index, self.current))
                    .auto_shrink([false, false])
                    .max_height(height - 26.)
                    .show(ui, |ui| {
                        Grid::new(("values", index, self.current))
                            .striped(true)
                            .spacing(vec2(6., 4.))
                            .show(ui, |ui| {
                                ui.strong("Tag");
                                ui.add_sized(
                                    [column, 22.],
                                    Label::new(RichText::new("Current file").strong())
                                        .halign(Align::Center),
                                );
                                ui.add_sized(
                                    [column, 22.],
                                    Label::new(RichText::new("Online release").strong())
                                        .halign(Align::Center),
                                )
                                .on_hover_text("Missing values never erase existing tags.");
                                ui.end_row();
                                for (slot, key) in matching::IMPORT.iter().copied().enumerate() {
                                    ui.checkbox(&mut self.fields[slot], LABEL[key])
                                        .on_hover_text("Use this field for all matched tracks");
                                    let old = song.map(|s| s.tags[key].as_str()).unwrap_or("");
                                    comparison_cell(ui, old, column, false);
                                    if !alternatives.is_empty() {
                                        let base = matching::values(&release.album, t)[slot];
                                        let source = self.sources[slot].as_ref().and_then(|id| {
                                            alternatives.iter().find(|r| &r.album.id == id)
                                        });
                                        let shown = source
                                            .map(|r| {
                                                sources::value(r, t, slot)
                                                    .unwrap_or("No unique match")
                                            })
                                            .unwrap_or(base)
                                            .to_string();
                                        let base = base.to_string();
                                        ui.horizontal(|ui| {
                                            ComboBox::from_id_salt(("source", slot))
                                                .width(85.)
                                                .selected_text(
                                                    source
                                                        .map(|r| provider_name(&r.album))
                                                        .unwrap_or("Selected"),
                                                )
                                                .show_ui(ui, |ui| {
                                                    ui.selectable_value(
                                                        &mut self.sources[slot],
                                                        None,
                                                        format!("Selected • {base}"),
                                                    );
                                                    for r in &alternatives {
                                                        let value = sources::value(r, t, slot);
                                                        ui.add_enabled_ui(value.is_ok(), |ui| {
                                                            ui.selectable_value(
                                                                &mut self.sources[slot],
                                                                Some(r.album.id.clone()),
                                                                format!(
                                                                    "{} • {} • {} • {}",
                                                                    provider_name(&r.album),
                                                                    value.unwrap_or(
                                                                        "No unique match"
                                                                    ),
                                                                    r.album.name,
                                                                    r.album.id
                                                                ),
                                                            );
                                                        });
                                                    }
                                                });
                                            if key == 1 && source.is_none() {
                                                ui.add(
                                                    TextEdit::singleline(&mut t.title)
                                                        .desired_width((column - 108.).max(72.)),
                                                );
                                            } else {
                                                comparison_cell(
                                                    ui,
                                                    &shown,
                                                    (column - 108.).max(72.),
                                                    !shown.is_empty() && old != shown,
                                                );
                                            }
                                        });
                                    } else if key == 1 {
                                        ui.add(
                                            TextEdit::singleline(&mut t.title)
                                                .desired_width(column - 10.),
                                        );
                                    } else {
                                        let value = matching::values(&release.album, t)[slot];
                                        comparison_cell(
                                            ui,
                                            value,
                                            column,
                                            !value.is_empty() && old != value,
                                        );
                                    }
                                    ui.end_row();
                                }
                                ui.strong("Cover art");
                                art_cell(
                                    ui,
                                    column,
                                    self.local_cover.as_ref().and_then(|v| v.1.as_ref()),
                                );
                                art_cell(ui, column, self.picture.as_ref().map(|v| &v.1));
                                ui.end_row();
                                if self.expanded {
                                    for (i, label) in LABEL.iter().enumerate() {
                                        if matching::IMPORT.contains(&i) {
                                            continue;
                                        }
                                        ui.label(*label);
                                        comparison_cell(
                                            ui,
                                            song.map(|s| s.tags[i].as_str()).unwrap_or(""),
                                            column,
                                            false,
                                        );
                                        ui.weak("—");
                                        ui.end_row();
                                    }
                                }
                            });
                    });
            });
        });
    }
    fn cover_detail(&mut self, ctx: &eg::Context) {
        let modal = eg::Modal::new(Id::new("cover-detail")).show(ctx, |ui| {
            preview(
                ui,
                self.picture.as_ref().map(|p| &p.1),
                ctx.screen_rect().height().min(600.) - 85.,
            );
            ui.button("Close").clicked()
        });
        if modal.inner || modal.should_close() {
            self.zoom = false;
        }
    }
    fn source_options(&mut self, ui: &mut Ui) {
        ui.selectable_value(&mut self.provider, Provider::Combined, "Combined")
            .on_hover_text(
                "Search iTunes and MusicBrainz together. Includes Discogs when a token is set.",
            );
        if ui.button("Clear search cache").clicked() {
            sources::clear();
            self.status = "Search and track cache cleared".into();
        }
        if ui
            .checkbox(&mut self.high, "High resolution")
            .on_hover_text("Try original MusicBrainz or 3000 px iTunes art before standard size")
            .changed()
        {
            self.picture = None;
            self.use_art = false;
        }
        if let Some(i) = self.choice {
            let a = &self.rows[i].album;
            if a.cover.starts_with("https://coverartarchive.org/release/")
                && a.cover.ends_with("/front-500")
                && !self.audit
                && !self.local.is_empty()
            {
                if let Some((bytes, t)) = &self.back {
                    preview(ui, Some(t), 38.);
                    if ui.button("Save back cover").clicked() {
                        self.status = match sources::save_back(&self.local, bytes) {
                            Ok(p) => format!("Saved {}", p.display()),
                            Err(e) => format!("{e:#}"),
                        };
                    }
                } else if ui.button("Get back cover").clicked() {
                    let mut back = a.clone();
                    back.cover = back.cover.replace("/front-500", "/back-500");
                    back.group.clear();
                    self.start(move || {
                        let Reply::Art(data) = art(&back)? else {
                            anyhow::bail!("No back cover")
                        };
                        Ok(Reply::Back(data))
                    });
                }
            }
        }
    }
    fn ui(&mut self, ui: &mut Ui) {
        if self.saving {
            return;
        }
        if !self.review.is_empty() {
            ui.heading(format!("Review {} files", self.review.len()));
            ui.label(&self.status);
            if self.staged.is_some() {
                ui.horizontal(|ui| {
                    preview(ui, self.picture.as_ref().map(|p| &p.1), 92.);
                    ui.label("Embed new front cover");
                });
            }
            if let Some(r) = self.choice.and_then(|i| self.rows.get(i)) {
                ui.label(format!(
                    "{} • {} • {}",
                    provider_name(&r.album),
                    r.album.name,
                    r.album.id
                ));
            }
            if self.retain {
                ui.label("Keep originals enabled • Backups retained for Undo.");
            } else {
                ui.label("After verification temporary backups are deleted. This online edit cannot be undone.");
            }
            for (i, id) in self.sources.iter().enumerate() {
                if self.fields[i] {
                    if let Some(id) = id {
                        if let Some(source) = self.rows.iter().find(|r| r.album.id == *id) {
                            ui.label(format!(
                                "{} • {} • {}",
                                LABEL[matching::IMPORT[i]],
                                provider_name(&source.album),
                                id
                            ));
                        }
                    }
                }
            }
            ui.horizontal(|ui| {
                if ui
                    .button(if self.folder {
                        "Cancel"
                    } else {
                        "Back to search"
                    })
                    .clicked()
                {
                    if self.folder {
                        self.close = true;
                    }
                    self.review.clear();
                    self.staged = None;
                }
                if ui.button("Apply changes").clicked() {
                    self.apply = true;
                }
            });
            ScrollArea::vertical()
                .id_salt("verified-web-review")
                .show(ui, |ui| {
                    for j in &self.review {
                        ui.separator();
                        ui.strong(j.dest.display().to_string());
                        for (i, label) in LABEL.iter().enumerate() {
                            if j.tags[i] != j.song.tags[i] {
                                ui.label(format!(
                                    "{label}    {} -> {}",
                                    j.song.tags[i].replace('℗', "(P)"),
                                    j.tags[i].replace('℗', "(P)")
                                ));
                            }
                        }
                    }
                });
            return;
        }
        self.poll(ui.ctx());
        if self.pending.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(80));
        }
        let busy = self.pending.is_some();
        if !self.groups.is_empty() {
            ui.add_enabled_ui(!busy, |ui| {
                let mut group = self.group;
                ComboBox::from_id_salt("scope")
                    .selected_text(format!(
                        "Album {} of {} • {}",
                        group + 1,
                        self.groups.len(),
                        self.groups[group].0.display()
                    ))
                    .show_ui(ui, |ui| {
                        for (i, (path, _)) in self.groups.iter().enumerate() {
                            ui.selectable_value(&mut group, i, path.display().to_string());
                        }
                    });
                if self.group != group {
                    self.select_group(group);
                }
            });
        }
        let mut find = false;
        ui.horizontal_top(|ui| {
            ui.add_enabled_ui(!busy, |ui| {
                ui.vertical(|ui| {
                    Grid::new("search-fields").num_columns(2).show(ui, |ui| {
                        for (label, value) in [
                            ("Artist", &mut self.artist),
                            ("Album", &mut self.title),
                            ("Year", &mut self.year),
                        ] {
                            ui.label(label);
                            let response = ui.add(TextEdit::singleline(value).desired_width(245.));
                            if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                find = true;
                            }
                            ui.end_row();
                        }
                    });
                    ui.checkbox(&mut self.album_only, "Classical search (album name only)");
                });
            });
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    find |= ui.add_enabled(!busy, Button::new("Search")).clicked();
                    if ui
                        .add_enabled(
                            !busy && self.more && self.last.as_ref() == Some(&self.query()),
                            Button::new("Load next results page"),
                        )
                        .clicked()
                    {
                        self.find(true);
                    }
                });
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !busy && !self.rows.is_empty(),
                            Button::new("Load all albums’ tracks"),
                        )
                        .clicked()
                    {
                        self.queue = self
                            .rows
                            .iter()
                            .enumerate()
                            .filter(|(_, r)| r.tracks.is_empty())
                            .map(|(i, _)| i)
                            .collect();
                        self.poll(ui.ctx());
                    }
                    if ui
                        .add_enabled(self.pending.is_some(), Button::new("Stop"))
                        .clicked()
                    {
                        self.stop();
                    }
                });
                if ui
                    .add_enabled(
                        self.pending.is_none() && self.choice.is_some(),
                        Button::new("Load selected album tracks"),
                    )
                    .clicked()
                {
                    self.queue.push_back(self.choice.unwrap());
                    self.poll(ui.ctx());
                }
            });
            ui.add_space(12.);
            ui.vertical(|ui| {
                ui.strong(format!(
                    "{} files selected   •   {}",
                    self.selected,
                    time(self.seconds)
                ));
                ui.small("Compare editions before selecting a release.");
                ui.small(if self.audit {
                    "Return the downloaded picture to Album Audit."
                } else {
                    "Review and apply changes here."
                });
            });
        });
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Search in");
                let previous = self.provider;
                ui.selectable_value(&mut self.provider, Provider::Apple, "iTunes");
                ui.selectable_value(&mut self.provider, Provider::MusicBrainz, "MusicBrainz");
                ui.selectable_value(&mut self.provider, Provider::Discogs, "Discogs");
                self.source_options(ui);
                if self.provider != previous {
                    self.rows.clear();
                    self.choose(None);
                    self.more = false;
                    self.status = "Enter search terms and choose Search.".into();
                }
                if self.provider == Provider::Discogs {
                    ui.add(
                        TextEdit::singleline(&mut self.token)
                            .password(true)
                            .hint_text("Personal token")
                            .desired_width(130.),
                    );
                    ui.hyperlink_to("Get token", "https://www.discogs.com/settings/developers");
                    ui.checkbox(&mut self.masters, "Masters only");
                    ui.add(
                        TextEdit::singleline(&mut self.release_id)
                            .hint_text(if self.masters {
                                "Master ID"
                            } else {
                                "Release ID"
                            })
                            .desired_width(95.),
                    )
                    .on_hover_text("Numeric ID overrides artist, album and year");
                } else if self.provider == Provider::MusicBrainz {
                    ui.add(
                        TextEdit::singleline(&mut self.barcode)
                            .hint_text("Barcode (optional)")
                            .desired_width(150.),
                    )
                    .on_hover_text("A barcode overrides artist, album and year");
                }
                if ui
                    .add_enabled(
                        self.selected > 1 && !self.rows.is_empty(),
                        Button::new("Rank editions"),
                    )
                    .on_hover_text(
                        "Load all tracks first to compare durations in current file order",
                    )
                    .clicked()
                {
                    self.rank();
                }
            });
        });
        if find && self.pending.is_none() {
            self.find(false);
        }
        ui.separator();
        let mut fetch_art = false;
        let mut clicked = None;
        let mut load = false;
        let active = self.pending.is_none();
        let area = (ui
            .available_height()
            .min(ui.ctx().screen_rect().height() - 152.)
            - 158.)
            .max(245.);
        if self.split == 0. {
            self.split = 0.44;
        }
        let table_height = (area * self.split).clamp(85., area - 150.);
        let details = area - table_height;
        let width = ui.available_width();
        let flex = (width - 502.).max(350.);
        let widths = [
            flex * 0.31,
            flex * 0.4,
            49.,
            flex * 0.29,
            55.,
            63.,
            116.,
            104.,
            50.,
        ];
        ScrollArea::both()
            .id_salt("editions")
            .auto_shrink([false, false])
            .max_height(table_height)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(5., 2.);
                ui.horizontal(|ui| {
                    for (label, w) in [
                        "Artist", "Album", "Year", "Label", "Tracks", "Time", "Edition", "Source",
                        "Art",
                    ]
                    .iter()
                    .zip(widths)
                    {
                        let (rect, _) = ui.allocate_exact_size(vec2(w, 21.), Sense::hover());
                        ui.painter().text(
                            rect.left_center() + vec2(3., 0.),
                            Align2::LEFT_CENTER,
                            *label,
                            TextStyle::Button.resolve(ui.style()),
                            ui.visuals().strong_text_color(),
                        );
                    }
                });
                let mut link = false;
                for (i, r) in self.rows.iter().enumerate() {
                    let a = &r.album;
                    let chosen = self.choice == Some(i);
                    let bg = if chosen {
                        ui.visuals().selection.bg_fill
                    } else if i % 2 == 0 {
                        ui.visuals().faint_bg_color
                    } else {
                        ui.visuals().extreme_bg_color
                    };
                    let mut pick = false;
                    Frame::NONE.fill(bg).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let count = if r.tracks.is_empty() {
                                a.count
                            } else {
                                Some(r.tracks.len() as u64)
                            }
                            .map(|v| v.to_string())
                            .unwrap_or_default();
                            let total = duration(&r.tracks);
                            let info = match difference(&r.tracks, &self.durations) {
                                Some(delta) => format!("Δ {delta}s • {}", a.info),
                                None => a.info.clone(),
                            };
                            for (v, w) in [
                                a.artist.as_str(),
                                &a.name,
                                &a.year,
                                &a.label,
                                &count,
                                if r.failed { "Failed" } else { &total },
                                &info,
                            ]
                            .into_iter()
                            .zip(widths)
                            {
                                let (rect, resp) =
                                    ui.allocate_exact_size(vec2(w, 23.), Sense::click());
                                ui.painter_at(rect).text(
                                    rect.left_center() + vec2(3., 0.),
                                    Align2::LEFT_CENTER,
                                    v,
                                    TextStyle::Body.resolve(ui.style()),
                                    ui.visuals().text_color(),
                                );
                                let resp = resp.on_hover_text(v);
                                pick |= resp.clicked() || resp.double_clicked();
                                if active && resp.double_clicked() {
                                    pick = true;
                                }
                            }
                            ui.allocate_ui_with_layout(
                                vec2(widths[7], 23.),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.set_min_width(widths[7]);
                                    link |= ui
                                        .hyperlink_to(
                                            if a.id.starts_with("d:") {
                                                "Discogs"
                                            } else if a.id.contains('-') {
                                                "MusicBrainz"
                                            } else {
                                                "iTunes"
                                            },
                                            &a.link,
                                        )
                                        .clicked();
                                },
                            );
                            if ui
                                .add_enabled(
                                    active,
                                    Button::new(if chosen && self.picture.is_some() {
                                        "View"
                                    } else {
                                        "Get"
                                    }),
                                )
                                .clicked()
                            {
                                pick = true;
                                if chosen && self.picture.is_some() {
                                    self.zoom = true;
                                } else {
                                    fetch_art = true;
                                }
                            }
                        });
                    });
                    if active && pick && !link {
                        clicked = Some(i);
                    }
                }
            });
        if let Some(i) = clicked {
            self.choose(Some(i));
        }
        let (rect, drag) = ui.allocate_exact_size(vec2(width, 12.), Sense::drag());
        let drag = drag
            .on_hover_cursor(CursorIcon::ResizeVertical)
            .on_hover_text("Drag to resize results and album tracks");
        if drag.dragged() {
            self.split =
                (self.split + drag.drag_delta().y / area).clamp(85. / area, 1. - 150. / area);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.center().y,
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
        ui.painter().rect_filled(
            Rect::from_center_size(rect.center(), vec2(68., 5.)),
            2.,
            ui.visuals().text_color(),
        );
        let selected = self.choice;
        let separate = self.audit;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                vec2(if separate { width - 145. } else { width }, details),
                Layout::top_down(Align::Min),
                |ui| {
                    self.compare(ui, details);
                },
            );
            if !separate {
                return;
            }
            ui.vertical(|ui| {
                ui.strong("Cover art");
                if let Some((_, t)) = &self.picture {
                    preview(ui, Some(t), 108.);
                } else if ui
                    .add_enabled(active && selected.is_some(), Button::new("Download cover"))
                    .clicked()
                {
                    fetch_art = true;
                }
            });
        });
        ui.separator();
        if !self.audit {
            ui.horizontal_wrapped(|ui| {
                if !separate
                    && selected.is_some()
                    && self.picture.is_none()
                    && ui
                        .add_enabled(active, Button::new("Download cover"))
                        .clicked()
                {
                    fetch_art = true;
                }
                let mut all = self.fields.iter().all(|v| *v);
                if ui
                    .checkbox(&mut all, "All tags")
                    .on_hover_text(
                        "Select or clear every importable text tag. Artwork is separate.",
                    )
                    .changed()
                {
                    self.fields.fill(all);
                }
                ui.separator();
                for (slot, field) in self.fields.iter_mut().enumerate() {
                    ui.checkbox(field, LABEL[matching::IMPORT[slot]]);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Skip");
                ui.add(DragValue::new(&mut self.skip).range(0..=999));
                ui.checkbox(&mut self.mapping.fill_only, "Fill empty fields only");
                ui.checkbox(
                    &mut self.mapping.use_positions,
                    "Match disc and track numbers",
                )
                .on_hover_text("Off uses checked files in list order");
                if self.mapping.use_positions {
                    ui.checkbox(&mut self.mapping.folder_disc, "Use CD / Disc folders");
                }
                ui.checkbox(&mut self.expanded, "Show all local fields");
            });
        }
        let use_tags = self.fields.iter().any(|v| *v);
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled(
                self.picture.is_some(),
                Checkbox::new(
                    &mut self.use_art,
                    if self.audit {
                        "Use this cover"
                    } else {
                        "Embed cover"
                    },
                ),
            );
            if self.use_art {
                ui.label("Max edge");
                ComboBox::from_id_salt("cover-size")
                    .selected_text(if self.max_size == 0 {
                        "Original".into()
                    } else {
                        format!("{} px", self.max_size)
                    })
                    .show_ui(ui, |ui| {
                        for n in [0, 500, 800, 1200] {
                            ui.selectable_value(
                                &mut self.max_size,
                                n,
                                if n == 0 {
                                    "Original".into()
                                } else {
                                    format!("{n} px")
                                },
                            );
                        }
                    });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Cancel").clicked() {
                    self.close = true;
                }
                load |= ui
                    .add_enabled(
                        active
                            && selected.is_some()
                            && (self.audit || self.selected > 0)
                            && (use_tags || self.use_art),
                        Button::new(if self.audit {
                            "Return cover to audit"
                        } else {
                            "Review changes"
                        }),
                    )
                    .clicked();
            });
        });
        if let Some(i) = selected {
            if fetch_art {
                let a = self.rows[i].album.clone();
                self.status = "Downloading cover…".into();
                let high = self.high;
                self.start(move || if high { sources::high_res(&a) } else { art(&a) });
            } else if load && active && (use_tags || self.use_art) {
                if use_tags && self.rows[i].tracks.is_empty() {
                    self.load_after = true;
                    self.queue.push_back(i);
                    self.poll(ui.ctx());
                } else {
                    self.accept = true;
                }
            }
        }
        ui.horizontal(|ui| {
            if self.pending.is_some() {
                ui.spinner();
            }
            ui.add(Label::new(&self.status).truncate())
                .on_hover_text(&self.status);
        });
    }
}

impl App {
    pub fn folder_to_files(&mut self) {
        let (Some(bytes), Some(tex)) = (&self.browser.folder_bytes, &self.browser.folder_tex)
        else {
            return;
        };
        let mut w = Web {
            folder: true,
            picture: Some((bytes.clone(), tex.clone())),
            staged: Some(bytes.clone()),
            ..Default::default()
        };
        for s in self.songs.iter().filter(|s| s.selected) {
            w.review.push(Job {
                target: None,
                dest: s.path.clone(),
                song: s.clone(),
                tags: s.tags.clone(),
            });
        }
        if w.review.is_empty() {
            self.status = "Check tracks to receive folder artwork".into();
            return;
        }
        self.web = Some(w);
    }
    pub fn open_web(&mut self) {
        if self.scanning() {
            self.status = "Wait for the folder scan to finish".into();
            return;
        }
        let mut web = Web {
            token: std::env::var("GROOVETAG_DISCOGS_TOKEN").unwrap_or_default(),

            status: "Enter an artist or album and choose Search.".into(),
            ..Default::default()
        };
        for s in self.songs.iter().filter(|s| s.selected) {
            web.local.push(s.clone());
            web.durations.push(s.secs);
            web.selected += 1;
            web.seconds += s.secs;
        }
        if let Some(s) = self
            .songs
            .iter()
            .find(|s| {
                Some(&s.path) == self.browser.focus.as_ref() && (web.selected == 0 || s.selected)
            })
            .or_else(|| self.songs.iter().find(|s| s.selected))
        {
            web.artist = if s.tags[7].is_empty() {
                s.tags[0].clone()
            } else {
                s.tags[7].clone()
            };
            web.title = s.tags[2].clone();
            web.year = s.tags[3].chars().take(4).collect();
        }
        if web.selected == 0 {
            web.status = "Check tracks before opening F9 to apply changes.".into();
        }
        web.group_albums(self.browser.focus.as_deref());
        self.web = Some(web);
    }
    pub fn audit_search(&mut self, artist: String, title: String, year: String, provider: usize) {
        let mut w = Web {
            artist,
            title,
            year,
            provider: [Provider::Apple, Provider::MusicBrainz, Provider::Discogs][provider],
            audit: true,
            token: std::env::var("GROOVETAG_DISCOGS_TOKEN").unwrap_or_default(),
            ..Default::default()
        };
        w.find(false);
        self.web = Some(w);
    }
    fn stage_web(&self, web: &mut Web) -> Result<()> {
        let row = web
            .rows
            .get(web.choice.context("Select a release")?)
            .context("Missing release")?;
        let tracks = web.fields.iter().any(|v| *v);
        ensure!(tracks || web.use_art, "Choose a tag or cover");
        ensure!(!tracks || !row.tracks.is_empty(), "Load tracks first");
        let cover = if web.use_art {
            Some(resize(
                &web.picture.as_ref().context("Download a cover first")?.0,
                web.max_size,
            )?)
        } else {
            None
        };
        let (album, merged) = sources::merge(row, &web.rows, &web.fields, &web.sources)?;
        let songs = if web.groups.is_empty() {
            self.songs.iter().filter(|s| s.selected).cloned().collect()
        } else {
            web.local.clone()
        };
        let plan = App {
            root: self.root.clone(),
            songs,
            tab: 3,
            album: Some(album),
            tracks: if tracks { merged } else { vec![] },
            mapping: matching::Mapping {
                fields: web.fields,
                ..web.mapping.clone()
            },
            offset: web.skip,
            cover,
            ..Default::default()
        };
        web.review = plan.plan()?;
        web.staged = plan.cover;
        Ok(())
    }
    fn web_progress(&self, ui: &mut Ui, web: &mut Web) {
        if let Some(b) = &self.writing {
            ui.heading(format!("{} of {} verified", b.completed, b.total));
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        } else {
            ui.heading(&self.status);
        }
        self.progress_rows(ui, ui.available_height() - 55.);
        if self.writing.is_none() {
            ui.with_layout(Layout::bottom_up(Align::Max), |ui| {
                if ui.button("Close").clicked() {
                    web.close = true;
                }
            });
        }
    }
    pub fn web_window(&mut self, ctx: &eg::Context) {
        let Some(mut web) = self.web.take() else {
            return;
        };
        let title = format!(
            "Load Album Titles from Web   [selected files: {}   selected time: {}]   —   GrooveTag",
            web.selected,
            time(web.seconds)
        );
        web.retain = self.browser.prefs.retain;
        let title = if web.folder {
            "Embed folder artwork".into()
        } else if web.audit {
            "Find album artwork".to_owned()
        } else {
            title
        };
        let parent = ctx.input(|i| i.viewport().outer_rect.or(i.viewport().inner_rect));
        // A centered anchor locks both dragging and edge resizing. Always ask
        // for a native window, even when Wayland hides global coordinates.
        let size = *web.initial_size.get_or_insert_with(|| {
            vec2(1150., 705.)
                .min(ctx.screen_rect().size() - vec2(20., 42.))
                .max(vec2(870., 550.))
        });
        let mut builder = ViewportBuilder::default()
            .with_title(&title)
            .with_inner_size(size)
            .with_decorations(true)
            .with_min_inner_size([870., 550.])
            .with_resizable(true);
        if web.origin.is_none() && !web.placed {
            web.origin = parent.map(|r| r.center() - size / 2.);
        }
        if let Some(pos) = web.origin {
            builder = builder.with_position(pos);
        }
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("online-lookup"),
            builder,
            |child, class| {
                // Correct window-manager placement once after native decorations are measured.
                if !web.placed && class != ViewportClass::Embedded {
                    web.placed = true;
                    if let (Some(parent), Some(actual)) =
                        (parent, child.input(|i| i.viewport().outer_rect))
                    {
                        let pos = parent.center() - actual.size() / 2.;
                        web.origin = Some(pos);
                        child.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
                    }
                }
                if web.saving {
                    CentralPanel::default().show(child, |ui| {
                        self.web_progress(ui, &mut web);
                        if self.writing.is_some() {
                            child.send_viewport_cmd(ViewportCommand::CancelClose);
                            ctx.request_repaint_after(std::time::Duration::from_millis(100));
                        } else if child.input(|i| i.viewport().close_requested()) {
                            web.close = true;
                        }
                    });
                    return;
                }
                if child.input(|i| {
                    (!web.zoom && i.key_pressed(Key::Escape)) || i.viewport().close_requested()
                }) {
                    web.close = true;
                    return;
                }
                if class == ViewportClass::Embedded {
                    let mut visible = true;
                    Window::new(&title)
                        .id(Id::new("online-embedded"))
                        .default_size(size)
                        .default_pos(child.screen_rect().center() - size / 2.)
                        .movable(true)
                        .resizable(true)
                        .open(&mut visible)
                        .vscroll(true)
                        .show(child, |ui| web.ui(ui));
                    if !visible {
                        web.close = true;
                    }
                } else {
                    CentralPanel::default().show(child, |ui| {
                        ScrollArea::vertical()
                            .id_salt("online-content")
                            .show(ui, |ui| web.ui(ui));
                    });
                }
                if web.zoom {
                    web.cover_detail(child);
                }
            },
        );
        if web.accept && !web.close {
            web.accept = false;
            if web.audit {
                if let Some((bytes, _)) = web.picture.take() {
                    self.albums.receive_cover(ctx, bytes, web.max_size);
                    web.close = true;
                }
            } else if let Err(e) = self.stage_web(&mut web) {
                web.status = format!("{e:#}");
            }
            ctx.request_repaint();
        }
        if web.apply && !web.close {
            web.apply = false;
            self.jobs = std::mem::take(&mut web.review);
            let previous = std::mem::replace(&mut self.cover, web.staged.take());
            let old_tab = std::mem::replace(&mut self.tab, 3);
            let result = self.start_batch(true);
            self.tab = old_tab;
            self.cover = previous;
            match result {
                Ok(()) => web.saving = true,
                Err(e) => web.status = format!("{e:#}"),
            }
            ctx.request_repaint();
        }
        if !web.close {
            self.web = Some(web);
        } else {
            ctx.request_repaint();
        }
    }
    pub fn compare_window(&mut self, ctx: &eg::Context) {
        if !self.compare_art {
            return;
        }
        dialog(ctx, "compare", "Compare cover art".into(), |ui| {
            let size = ((ctx.screen_rect().width() - 100.) / 2.)
                .min(ctx.screen_rect().height() - 180.)
                .min(550.);
            ui.set_width(size * 2. + 24.);
            ui.columns(2, |cols| {
                cols[0].strong("Folder cover");
                preview(&mut cols[0], self.browser.folder_tex.as_ref(), size);
                cols[1].strong(if self.cover.is_some() {
                    "Queued file cover"
                } else {
                    "Embedded file cover"
                });
                preview(&mut cols[1], self.texture.as_ref(), size);
            });
            if ui.button("Close").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.compare_art = false
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn album_only_preserves_year_and_unicode() {
        let mut web = Web {
            artist: "Various".into(),
            title: "Été".into(),
            year: "1987".into(),
            album_only: true,
            ..Default::default()
        };
        assert_eq!(web.query().0, r#"release:"Été" AND date:"1987""#);
        web.provider = Provider::Apple;
        assert_eq!(web.query(), ("Été".into(), "1987".into(), Provider::Apple));
    }
    #[test]
    fn switching_editions_discards_cover_selection() {
        let mut web = Web {
            choice: Some(0),
            use_art: true,
            ..Default::default()
        };
        web.choose(Some(1));
        assert!(!web.use_art);
    }
    #[test]
    fn resized_cover_keeps_aspect_and_never_upscales() {
        let mut data = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(80, 40)
            .write_to(&mut data, image::ImageFormat::Png)
            .unwrap();
        let bytes = data.into_inner();
        assert_eq!(resize(&bytes, 100).unwrap(), bytes);
        let small = decode_cover(&resize(&bytes, 30).unwrap()).unwrap();
        assert_eq!((small.width(), small.height()), (30, 15));
    }
}

#[test]
fn edition_ranking_keeps_selection() {
    let edition = |id: &str, times: &[u64]| Release {
        album: Album {
            id: id.into(),
            ..Default::default()
        },
        tracks: times
            .iter()
            .map(|&t| Track {
                artist: String::new(),
                title: String::new(),
                disc: "1".into(),
                number: "1".into(),
                seconds: Some(t),
            })
            .collect(),
        failed: false,
    };
    let mut w = Web {
        selected: 2,
        durations: vec![100, 200],
        choice: Some(0),
        rows: vec![
            edition("wrong", &[200, 100]),
            edition("near", &[101, 202]),
            edition("single", &[100]),
        ],
        ..Default::default()
    };
    w.rank();
    assert_eq!(w.rows[0].album.id, "near");
    assert_eq!(w.choice, Some(1));
    assert_eq!(difference(&w.rows[0].tracks, &w.durations), Some(3));
    w.barcode = "077774644624".into();
    w.year = "2020".into();
    assert_eq!(w.query().0, "barcode:077774644624");
    assert_eq!(w.query().1, "");
    w.provider = Provider::Discogs;
    w.release_id = "123".into();
    assert_eq!(w.query().0, "r:123");
    w.masters = true;
    assert_eq!(w.query().0, "r:m:123");
}

#[test]
fn cover_only_album_batch_and_selected_fields() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("Music Updates/Artist - 1993 - Album");
    fs::create_dir_all(&root)?;
    let mut app = App {
        root: root.clone(),
        ..Default::default()
    };
    let src = root.join("01 - First.flac");
    ensure!(
        std::process::Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=duration=0.25",
                "-ac",
                "2",
                "-metadata",
                "track=01",
                "-metadata",
                "title=Original",
                "-metadata",
                "album=Album",
                "-metadata",
                "artist=Artist"
            ])
            .arg(&src)
            .status()?
            .success(),
        "fixture"
    );
    for i in 1..=11 {
        let path = if i == 1 {
            src.clone()
        } else {
            let path = root.join(format!("{i:02} - Song.flac"));
            fs::copy(&src, &path)?;
            path
        };
        let mut song = read(&path)?;
        song.selected = true;
        app.songs.push(song);
    }
    let mut grouped = Web::default();
    for name in ["A/CD 1/01.flac", "A/CD 2/01.flac", "B/01.flac"] {
        let mut song = app.songs[0].clone();
        song.path = root.join(name);
        grouped.local.push(song);
    }
    grouped.group_albums(Some(&root.join("B/01.flac")));
    assert_eq!(grouped.selected, 1);
    grouped.fields.fill(true);
    grouped.select_group(0);
    assert_eq!(grouped.selected, 2);
    assert!(grouped.fields.iter().all(|v| !*v));
    assert!(grouped
        .local
        .iter()
        .all(|s| s.path.starts_with(root.join("A"))));
    let mut cursor = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(600, 600).write_to(&mut cursor, image::ImageFormat::Jpeg)?;
    let bytes = cursor.into_inner();
    let back = sources::save_back(&app.songs, &bytes)?;
    assert_eq!(back, root.join("Back.jpg"));
    assert!(sources::save_back(&app.songs, &bytes).is_err());
    let ctx = eg::Context::default();
    let mut web = Web {
        choice: Some(0),
        rows: vec![Release::default()],

        use_art: true,
        picture: Some((bytes.clone(), texture(&ctx, &bytes)?)),
        ..Default::default()
    };
    app.stage_web(&mut web)?;
    assert_eq!(web.review.len(), 11);
    assert!(web.review.iter().all(|j| j.tags == j.song.tags));
    let paths: Vec<_> = app.songs.iter().map(|s| s.path.clone()).collect();
    app.jobs = std::mem::take(&mut web.review);
    app.tab = 3;
    app.cover = web.staged.take();
    app.start_batch(true)?;
    let start = std::time::Instant::now();
    while app.writing.is_some() {
        app.poll_batch();
        ensure!(start.elapsed().as_secs() < 100, "Batch timeout");
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    assert!(
        app.undo.is_empty() && !root.join(".groovetag-backups").exists(),
        "{}",
        app.status
    );
    assert!(app.progress.len() == 11 && app.progress.iter().all(|r| r.1 == 5));
    assert!(app.browser.focus.is_some());
    while app.scanning() {
        app.finish_scan(&ctx);
        ensure!(start.elapsed().as_secs() < 110, "Rescan timeout");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(app.texture.is_some());
    assert_eq!(app.songs.iter().filter(|s| s.selected && s.art).count(), 11);
    app.copy_art(&ctx, "Cover.jpg")?;
    assert_eq!(fs::read(root.join("Cover.jpg"))?, bytes);
    assert!(app.copy_art(&ctx, "Cover.jpg").is_err());
    assert!(app.copy_art(&ctx, "../outside.jpg").is_err());
    app.copy_art(&ctx, "custom.png")?;
    assert_eq!(
        image::guess_format(&fs::read(root.join("custom.png"))?)?,
        image::ImageFormat::Png
    );
    app.folder_to_files();
    let folder = app.web.take().unwrap();
    assert_eq!(folder.review.len(), 11);
    assert!(folder.review.iter().all(|j| j.song.tags == j.tags));
    for path in &paths {
        assert_eq!(artwork(path)?, bytes);
        assert_eq!(read(path)?.tags[1], "Original");
    }
    let mut song = read(&paths[0])?;
    song.selected = true;
    app.songs = vec![song];
    web.use_art = false;

    assert!(!web.fields.iter().any(|v| *v));
    assert!(app.stage_web(&mut web).is_err());
    web.fields[1] = true;
    web.rows[0].tracks.push(Track {
        title: "New title".into(),
        artist: "Different".into(),
        number: "7".into(),
        disc: "2".into(),
        seconds: None,
    });
    app.stage_web(&mut web)?;
    assert_eq!(web.review[0].tags[0], "Artist");
    assert_eq!(web.review[0].tags[1], "New title");
    assert!(web.staged.is_none());
    web.fields.fill(true);
    web.rows[0].album.label = "Example Label".into();
    web.rows[0].album.catalog = "CAT-123".into();
    web.rows[0].album.copyright = "Example owner".into();
    app.stage_web(&mut web)?;
    let tags = &web.review[0].tags;
    assert_eq!(tags[2], "Album");
    assert_eq!(tags[14], "Example owner");
    assert_eq!(tags[22], "Example Label");
    assert_eq!(tags[31], "CAT-123");
    Ok(())
}

#[test]
fn keyboard_track_comparison() {
    let ctx = eg::Context::default();
    let tracks = (0..3)
        .map(|i| Track {
            title: format!("Song {i}"),
            artist: String::new(),
            disc: "1".into(),
            number: i.to_string(),
            seconds: None,
        })
        .collect();
    let mut web = Web {
        choice: Some(0),
        rows: vec![Release {
            tracks,
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut press = |key, editing: bool| {
        let mut raw = eg::RawInput::default();
        raw.events.push(eg::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        let _ = ctx.run(raw, |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                if editing {
                    ui.text_edit_singleline(&mut web.artist).request_focus();
                }
                web.compare(ui, 320.);
            });
        });
        web.current
    };
    assert_eq!(press(Key::ArrowUp, false), 0);
    assert_eq!(press(Key::ArrowDown, false), 1);
    assert_eq!(press(Key::ArrowDown, false), 2);
    assert_eq!(press(Key::ArrowDown, false), 2);
    assert_eq!(press(Key::ArrowUp, false), 1);
    assert_eq!(press(Key::ArrowDown, true), 1);
    assert_eq!(web.rows[0].tracks[1].title, "Song 1");
    assert!(!web.fields.iter().any(|&f| f));
}
