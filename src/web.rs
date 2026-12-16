use super::*;
use std::collections::VecDeque;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Provider {
    #[default]
    MusicBrainz,
    Apple,
    Discogs,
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
    use_tags: bool,
    load_after: bool,
    accept: bool,
    close: bool,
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
    img.thumbnail(limit, limit)
        .write_to(&mut out, image::guess_format(bytes)?)?;
    Ok(out.into_inner())
}
impl Web {
    fn query(&self) -> (String, String, Provider) {
        let artist = if self.album_only {
            ""
        } else {
            self.artist.trim()
        };
        let title = self.title.trim();
        let year = self.year.trim().to_owned();
        let mut q = format!("{artist} {title}").trim().to_owned();
        if self.provider == Provider::Discogs && !self.release_id.trim().is_empty() {
            return (
                format!(
                    "r:{}{}",
                    if self.masters { "m:" } else { "" },
                    self.release_id.trim()
                ),
                String::new(),
                self.provider,
            );
        }
        if self.provider == Provider::Discogs && self.masters && !q.is_empty() {
            q = format!("master:{q}");
        }
        if self.provider == Provider::MusicBrainz && !self.barcode.trim().is_empty() {
            return (
                format!("barcode:{}", self.barcode.trim()),
                String::new(),
                self.provider,
            );
        }
        if self.provider == Provider::MusicBrainz && !q.is_empty() {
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
        (q, year, self.provider)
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
        self.start(move || {
            if query.2 == Provider::Discogs {
                discogs::search(&token, &query.0, &query.1, skip)
            } else {
                search_page(&query.0, query.2 == Provider::Apple, skip)
            }
        });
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
            self.picture = None;
            self.use_art = false;
            self.choice = index;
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
                Ok(Reply::Albums(albums)) => {
                    let year = &self.last.as_ref().unwrap().1;
                    self.offset += albums.len();
                    self.more = albums.len() >= 12;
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
                Ok(Reply::Art(bytes)) => match texture(ctx, &bytes) {
                    Ok(tex) => {
                        self.picture = Some((bytes, tex));
                        self.status = "Cover ready • Check Embed cover to stage it.".into();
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
            self.start(move || {
                if let Some(id) = album.id.strip_prefix("d:") {
                    discogs::tracks(id, &token)
                } else {
                    tracks(&album)
                }
            });
        }
    }
    fn ui(&mut self, ui: &mut Ui) {
        self.poll(ui.ctx());
        if self.pending.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(80));
        }
        let busy = self.pending.is_some();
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
                ui.small("Compare editions before loading tags.");
                ui.small("Changes require review in the main window.");
            });
        });
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Search in");
                let previous = self.provider;
                ui.selectable_value(&mut self.provider, Provider::Apple, "iTunes");
                ui.selectable_value(&mut self.provider, Provider::MusicBrainz, "MusicBrainz");
                ui.selectable_value(&mut self.provider, Provider::Discogs, "Discogs");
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
        let table_height = (ui.available_height() - 246.).max(110.);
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
                                load |= active && resp.double_clicked();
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
        ui.separator();
        let selected = self.choice;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width((width - 265.).max(300.));
                ui.strong("Album tracks");
                ScrollArea::vertical()
                    .id_salt("web-tracks")
                    .auto_shrink([false, false])
                    .max_height(129.)
                    .show(ui, |ui| {
                        if let Some(i) = selected {
                            let ts = &self.rows[i].tracks;
                            if ts.is_empty() {
                                ui.label(
                                    "Choose Load selected album tracks to preview titles here.",
                                );
                            }
                            for t in ts {
                                ui.label(format!(
                                    "{}.{:<3}    {}    {} — {}",
                                    t.disc,
                                    t.number,
                                    t.seconds.map(time).unwrap_or_default(),
                                    t.artist,
                                    t.title
                                ));
                            }
                        }
                    });
            });
            ui.add_space(12.);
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
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.use_tags, "Load tags");
            ui.add_enabled(
                self.picture.is_some(),
                Checkbox::new(&mut self.use_art, "Embed cover"),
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
                        active && selected.is_some() && (self.use_tags || self.use_art),
                        Button::new("Load Album"),
                    )
                    .clicked();
            });
        });
        if let Some(i) = selected {
            if fetch_art {
                let a = self.rows[i].album.clone();
                self.status = "Downloading cover…".into();
                self.start(move || art(&a));
            } else if load && active && (self.use_tags || self.use_art) {
                if self.use_tags && self.rows[i].tracks.is_empty() {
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
    pub fn open_web(&mut self) {
        if self.scanning() {
            self.status = "Wait for the folder scan to finish".into();
            return;
        }
        let mut web = Web {
            token: std::env::var("GROOVETAG_DISCOGS_TOKEN").unwrap_or_default(),
            use_tags: true,
            status: "Enter an artist or album and choose Search.".into(),
            ..Default::default()
        };
        for s in self.songs.iter().filter(|s| s.selected) {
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
        self.web = Some(web);
    }
    fn stage_web(&mut self, web: &Web, ctx: &eg::Context) -> Result<()> {
        let row = web
            .rows
            .get(web.choice.context("Select a release")?)
            .context("Missing release")?;
        ensure!(!web.use_tags || !row.tracks.is_empty(), "Load tracks first");
        let cover = if web.use_art {
            let bytes = resize(
                &web.picture.as_ref().context("Download a cover first")?.0,
                web.max_size,
            )?;
            let tex = texture(ctx, &bytes)?;
            Some((bytes, tex))
        } else {
            None
        };
        self.tab = 3;
        self.browser.prefs.collapsed = false;
        self.album = Some(row.album.clone());
        self.tracks = if web.use_tags {
            row.tracks.clone()
        } else {
            vec![]
        };
        self.offset = 0;
        self.mapping = Default::default();
        if let Some((bytes, tex)) = cover {
            self.cover = Some(bytes);
            self.texture = Some(tex);
            self.browser.prefs.hide_file = false;
        } else {
            self.cover = None;
            self.texture = None;
            if let Some(i) = self
                .songs
                .iter()
                .position(|s| Some(&s.path) == self.browser.focus.as_ref())
            {
                self.inspect(i, ctx);
            }
        }
        self.status = "Release loaded • Check files and preview before writing".into();
        Ok(())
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
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("online-lookup"),
            ViewportBuilder::default()
                .with_title(&title)
                .with_inner_size([1150., 705.])
                .with_min_inner_size([870., 550.])
                .with_resizable(true),
            |child, class| {
                if child.input(|i| {
                    (!web.zoom && i.key_pressed(Key::Escape)) || i.viewport().close_requested()
                }) {
                    web.close = true;
                    return;
                }
                if class == ViewportClass::Embedded {
                    Window::new(&title)
                        .default_size([990., 610.])
                        .show(child, |ui| web.ui(ui));
                } else {
                    CentralPanel::default().show(child, |ui| web.ui(ui));
                }
                if web.zoom {
                    let modal = eg::Modal::new(Id::new("cover-detail")).show(child, |ui| {
                        preview(
                            ui,
                            web.picture.as_ref().map(|p| &p.1),
                            child.screen_rect().height().min(600.) - 85.,
                        );
                        ui.button("Close").clicked()
                    });
                    if modal.inner || modal.should_close() {
                        web.zoom = false;
                    }
                }
            },
        );
        if web.accept && !web.close {
            match self.stage_web(&web, ctx) {
                Ok(()) => web.close = true,
                Err(e) => {
                    web.status = e.to_string();
                    web.accept = false;
                }
            }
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
