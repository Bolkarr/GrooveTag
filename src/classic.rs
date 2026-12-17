use super::*;

const TOKENS: [(&str, &str); 18] = [
    ("%1", "Artist"),
    ("%2", "Title"),
    ("%3", "Album"),
    ("%4", "Year"),
    ("%5", "Genre"),
    ("%6", "Track #"),
    ("%7", "File name"),
    ("%8", "File number"),
    ("%9", "Comment"),
    ("%0", "Bitrate"),
    ("%t", "Play time"),
    ("%b", "BPM"),
    ("%#", "Disc #"),
    ("%aa", "Album artist"),
    ("%co", "Conductor"),
    ("%cp", "Composer"),
    ("%d", "Skip text"),
    ("%f", "Format"),
];

pub fn light() -> Visuals {
    let mut v = Visuals::light();
    v.panel_fill = Color32::from_rgb(243, 243, 243);
    v.extreme_bg_color = Color32::WHITE;
    v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(18, 30, 47);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(251, 251, 251);
    v.widgets.inactive.bg_stroke = Stroke::new(1_f32, Color32::from_gray(197));
    v.selection.bg_fill = Color32::from_rgb(179, 217, 252);
    v.selection.stroke = Stroke::new(1_f32, Color32::from_rgb(12, 61, 104));
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.active,
        &mut v.widgets.hovered,
    ] {
        w.corner_radius = CornerRadius::same(2);
    }
    v
}

fn change_case(s: &str, mode: usize) -> String {
    match mode {
        1 => s.to_lowercase(),
        2 => s.to_uppercase(),
        3 | 4 => {
            let mut start = true;
            let mut result = String::new();
            for c in s.chars() {
                if start && c.is_alphabetic() {
                    result.extend(c.to_uppercase());
                    start = false
                } else {
                    result.extend(c.to_lowercase());
                    if mode == 3 && (c.is_whitespace() || c == '_' || c == '-') {
                        start = true
                    }
                }
            }
            result
        }
        _ => s.to_owned(),
    }
}
fn case_ui(ui: &mut Ui, mode: &mut usize) {
    let mut on = *mode != 0;
    if ui.checkbox(&mut on, "Case").changed() {
        *mode = if on { 3 } else { 0 }
    }
    ui.add_enabled_ui(on, |ui| {
        Grid::new("case").spacing([18., 2.]).show(ui, |ui| {
            ui.radio_value(mode, 1, "lower");
            ui.radio_value(mode, 3, "Capitalize First Letter");
            ui.end_row();
            ui.radio_value(mode, 2, "UPPER");
            ui.radio_value(mode, 4, "Capitalize first word");
            ui.end_row();
        });
    });
}
impl App {
    pub fn format_name(&self, p: &Path) -> String {
        let mut v = change_case(
            &p.file_stem().unwrap_or_default().to_string_lossy(),
            self.case,
        );
        if self.underscores {
            v = v.replace(' ', "_")
        }
        v
    }
    pub fn parse_name(&self, s: &Song) -> Result<Fields> {
        // Empty extraction slots distinguish untouched metadata from captured text.
        let mut parsed = Fields::default();
        mask(s, &self.pattern, &mut parsed, true, 1)?;
        let mut tags = s.tags.clone();
        for (i, text) in parsed.iter_mut().enumerate() {
            if text.is_empty() {
                continue;
            }
            if self.import_spaces {
                *text = text.replace('_', " ")
            }
            tags[i] = change_case(text, self.import_case)
        }
        Ok(tags)
    }
    fn example(&self) -> String {
        let Some(song) = self
            .songs
            .iter()
            .find(|s| s.selected)
            .or_else(|| self.songs.first())
        else {
            let mut hint = self.pattern.clone();
            for (key, name) in TOKENS {
                hint = hint.replace(key, &format!("<{name}>"))
            }
            return hint;
        };
        if self.tab == 2 {
            return match self.parse_name(song) {
                Ok(tags) => tags
                    .iter()
                    .enumerate()
                    .filter(|(i, v)| **v != song.tags[*i])
                    .map(|(i, v)| format!("{} = {v}", LABEL[i]))
                    .collect::<Vec<_>>()
                    .join("   "),
                Err(e) => e.to_string(),
            };
        }
        match mask(song, &self.pattern, &mut song.tags.clone(), false, 1) {
            Ok(path) => path
                .with_file_name(format!(
                    "{}.{}",
                    self.format_name(&path),
                    song.path.extension().unwrap_or_default().to_string_lossy()
                ))
                .display()
                .to_string(),
            Err(e) => e.to_string(),
        }
    }
    fn review(&mut self) {
        match self.plan() {
            Ok(jobs) => self.jobs = jobs,
            Err(e) => self.status = format!("{e:#}"),
        }
    }
    fn actions(&mut self, ui: &mut Ui) {
        let selected = self.songs.iter().any(|s| s.selected);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(selected, Button::new("Preview").min_size(vec2(82., 20.)))
                .clicked()
            {
                self.review()
            }
            let label = match self.tab {
                0 => "Rename…",
                1 => "Save Tags…",
                _ => "Write Tags…",
            };
            if ui
                .add_enabled(selected, Button::new(label).min_size(vec2(88., 20.)))
                .on_hover_text("Review the changes before writing")
                .clicked()
            {
                self.review()
            }
            if ui
                .add_enabled(
                    !self.undo.is_empty(),
                    Button::new("Undo").min_size(vec2(72., 20.)),
                )
                .clicked()
            {
                self.undo_dialog = true
            }
        });
    }
    pub fn load_unchecked(&mut self) {
        if self.copied {
            return;
        }
        let mut rows: Vec<_> = self
            .songs
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.selected.then_some(i))
            .collect();
        if let Some(path) = self
            .browser
            .single
            .as_ref()
            .or_else(|| self.browser.focus.as_ref().filter(|_| rows.is_empty()))
        {
            rows = self
                .songs
                .iter()
                .position(|s| &s.path == path)
                .into_iter()
                .collect();
        }
        if self.loaded_rows == rows && self.loaded_checks == self.enabled {
            return;
        }
        self.loaded_rows = rows;
        self.loaded_checks = self.enabled.clone();
        self.mixed.fill(false);
        for i in 0..LABEL.len() {
            if self.enabled[i] {
                continue;
            }
            if let Some((&first, rest)) = self.loaded_rows.split_first() {
                let source = &self.songs[first].tags[i];
                self.mixed[i] = rest.iter().any(|&j| self.songs[j].tags[i] != *source);
                if !self.mixed[i] {
                    self.edits[i].clone_from(source);
                    continue;
                }
            }
            self.edits[i].clear();
        }
    }
    pub fn field(&mut self, ui: &mut Ui, i: usize, width: f32) {
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                vec2(if self.extra { 154. } else { 98. }, 20.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_width(if self.extra { 154. } else { 98. });
                    ui.checkbox(&mut self.enabled[i], LABEL[i])
                        .on_hover_text(IDS[i]);
                },
            );
            let field = if i == 10 || i == 9 {
                TextEdit::multiline(&mut self.edits[i]).desired_rows(2)
            } else {
                TextEdit::singleline(&mut self.edits[i])
            };
            let hint = if self.mixed[i] && !self.enabled[i] {
                "Mixed values"
            } else {
                ""
            };
            ui.add_enabled(self.enabled[i], field.hint_text(hint).desired_width(width));
        });
    }
    pub fn editor(&mut self, ui: &mut Ui) {
        if self.tab == 3 {
            self.online(ui);
            self.actions(ui);
            return;
        }
        if self.tab == 1 {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(345.);
                    for i in [0, 2, 3, 4, 9] {
                        self.field(ui, i, 224.)
                    }
                });
                ui.vertical(|ui| {
                    ui.set_width(380.);
                    ui.label("Only checked fields will change. A checked blank clears the field.");
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.number, "Auto track #");
                        ui.add(DragValue::new(&mut self.start).range(1..=9999));
                        ui.checkbox(&mut self.trim, "Trim all");
                        ui.checkbox(&mut self.swap, "Swap artist / title");
                    });
                    if self.number {
                        ui.horizontal(|ui| {
                            ui.label("Step");
                            ui.add(DragValue::new(&mut self.step).range(1..=999));
                            ui.label("Digits");
                            ui.add(DragValue::new(&mut self.padding).range(1..=3));
                            ComboBox::from_id_salt("reset")
                                .selected_text(["Continuous", "By folder", "By disc"][self.restart])
                                .show_ui(ui, |ui| {
                                    for (i, label) in
                                        ["Continuous", "By folder", "By disc"].iter().enumerate()
                                    {
                                        ui.selectable_value(&mut self.restart, i, *label);
                                    }
                                });
                        });
                    }
                    ui.horizontal(|ui| {
                        let focused = self
                            .songs
                            .iter()
                            .find(|s| Some(&s.path) == self.browser.focus.as_ref());
                        if ui
                            .add_enabled(focused.is_some(), Button::new("Copy from Focused File"))
                            .clicked()
                        {
                            self.edits = focused.unwrap().tags.clone();
                            self.copied = true;
                            self.mixed.fill(false);
                            self.enabled = Default::default();
                            self.browser.single = None;
                        }
                        if ui.button("Edit All Supported Tag Fields").clicked() {
                            self.extra = true
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Clear inputs").clicked() {
                            self.reset()
                        }
                        ui.label(format!(
                            "{} fields checked",
                            self.enabled.iter().filter(|&&v| v).count()
                        ));
                    });
                    self.actions(ui);
                });
            });
            return;
        }
        let import = self.tab == 2;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(345.);
                ui.horizontal(|ui| {
                    ui.label("File name mask");
                    ui.add(TextEdit::singleline(&mut self.pattern).desired_width(134.));
                    ComboBox::from_id_salt("presets")
                        .width(23.)
                        .selected_text("")
                        .show_ui(ui, |ui| {
                            for (name, p) in &self.browser.prefs.profiles[import as usize] {
                                ui.selectable_value(&mut self.pattern, p.clone(), name);
                            }
                            for p in &self.browser.prefs.history[import as usize] {
                                ui.selectable_value(&mut self.pattern, p.clone(), p);
                            }
                            for p in [
                                "%aa/%3/Disc %#/%6 - %2",
                                "%3/%6 - %1 - %2",
                                "%1 - %2",
                                "%6 - %2",
                                "%6 - %1 - %2",
                                "%1 - %3 - %6 - %2",
                                "%aa/%3/%6 - %2",
                                "%#.%6 - %2",
                                "%d - %1 - %2",
                            ] {
                                if import || !p.contains("%d") {
                                    ui.selectable_value(&mut self.pattern, p.to_owned(), p);
                                }
                            }
                        });
                    if ui.button("Mask Editor").clicked() {
                        self.mask_draft = self.pattern.clone();
                        self.mask_dialog = true
                    }
                });
                ui.label(if import {
                    "File name preview"
                } else {
                    "Result preview"
                });
                let preview = self.example();
                Frame::NONE
                    .fill(ui.visuals().extreme_bg_color)
                    .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                    .inner_margin(2.)
                    .show(ui, |ui| {
                        ui.add_sized(
                            [332., 16.],
                            Label::new(&preview).truncate().halign(Align::Min),
                        )
                        .on_hover_text(&preview);
                    });
                if import {
                    ui.checkbox(&mut self.import_spaces, "Replace underscores with spaces");
                    case_ui(ui, &mut self.import_case)
                } else {
                    ui.checkbox(&mut self.underscores, "Replace spaces with underscores");
                    case_ui(ui, &mut self.case)
                }
            });
            ui.add_space(6.);
            ui.vertical(|ui| {
                ui.set_width(378.);
                ui.strong(if import {
                    "File name variables"
                } else {
                    "Rename variables"
                });
                let fields = if import {
                    [0, 1, 2, 3, 4, 5, 8, 11, 12, 13, 14, 15, 16, 6, 7]
                } else {
                    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]
                };
                Grid::new("mask-key")
                    .spacing([12., 0.])
                    .min_col_width(103.)
                    .min_row_height(14.)
                    .show(ui, |ui| {
                        for row in 0..5 {
                            for col in 0..3 {
                                let (key, label) = TOKENS[fields[col * 5 + row]];
                                if ui
                                    .add(
                                        Label::new(format!("{key} - {label}"))
                                            .sense(Sense::click()),
                                    )
                                    .on_hover_text("Append to mask")
                                    .clicked()
                                {
                                    self.pattern.push_str(key)
                                }
                            }
                            ui.end_row();
                        }
                    });
                ui.label(if import {
                    "Use %d to skip text. The extension is ignored."
                } else {
                    "Use / for folders. Missing fields block the rename."
                });
                self.actions(ui);
            });
        });
    }
    pub fn dialogs(&mut self, ctx: &eg::Context) {
        if self.mask_dialog {
            dialog(ctx, "mask_dialog", "Mask Editor".into(), |ui| {
                ui.set_width(498.);

                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut self.profile_name).hint_text("Profile name"));
                    let profiles = &mut self.browser.prefs.profiles[self.tab / 2];
                    if ui
                        .add_enabled(
                            !self.profile_name.trim().is_empty(),
                            Button::new("Save profile"),
                        )
                        .clicked()
                    {
                        profiles.insert(self.profile_name.clone(), self.mask_draft.clone());
                    }
                    if ui.button("Delete profile").clicked() {
                        profiles.remove(&self.profile_name);
                    }
                });
                if self.tab == 0 {
                    ui.small("Fallback example   {albumartist|Various Artists}/%3/%6 - %2");
                }
                ui.add(TextEdit::singleline(&mut self.mask_draft).desired_width(486.));
                ui.horizontal_wrapped(|ui| {
                    for (key, label) in TOKENS {
                        if key == "%d" && self.tab != 2 {
                            continue;
                        }
                        if ui.button(format!("{key}  {label}")).clicked() {
                            self.mask_draft.push_str(key)
                        }
                    }
                });
                ui.horizontal(|ui| {
                    for sep in [" - ", " / ", ".", "_", " (", ")"] {
                        if ui.button(sep).clicked() {
                            self.mask_draft
                                .push_str(if sep == " / " { "/" } else { sep })
                        }
                    }
                    if ui.button("Clear").clicked() {
                        self.mask_draft.clear()
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Use mask").clicked() {
                        self.pattern = self.mask_draft.clone();
                        self.mask_dialog = false
                    }
                    if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        self.mask_dialog = false
                    }
                });
            });
        }
        if self.extra {
            self.tag_editor(ctx);
        }
    }
}

pub fn folder_icon(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(16., 14.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(
        Rect::from_min_size(rect.min + vec2(0., 1.), vec2(8., 6.)),
        1.,
        Color32::from_rgb(221, 143, 32),
    );
    p.rect_filled(
        Rect::from_min_size(rect.min + vec2(0., 4.), vec2(16., 10.)),
        1.,
        Color32::from_rgb(245, 176, 45),
    );
    p.rect_filled(
        Rect::from_min_size(rect.min + vec2(1., 5.), vec2(14., 7.)),
        1.,
        Color32::from_rgb(255, 214, 99),
    );
}
fn tool(ui: &mut Ui, icon: usize, tip: &str) -> bool {
    let (r, res) = ui.allocate_exact_size(vec2(23., 21.), Sense::click());
    let p = ui.painter();
    if res.hovered() {
        p.rect_filled(r, 2., ui.visuals().selection.bg_fill);
    }
    let c = r.center();
    let blue = Color32::from_rgb(35, 122, 206);
    let ink = if ui.visuals().dark_mode {
        Color32::LIGHT_GRAY
    } else {
        Color32::from_rgb(30, 61, 101)
    };
    let stroke = Stroke::new(1.5_f32, ink);
    let line = |a, b| {
        p.line_segment([c + a, c + b], stroke);
    };
    match icon {
        0 => {
            p.rect_filled(
                Rect::from_center_size(c + vec2(-4., -5.), vec2(9., 5.)),
                1.,
                Color32::from_rgb(238, 145, 12),
            );
            p.rect_filled(
                Rect::from_center_size(c, vec2(17., 11.)),
                1.,
                Color32::from_rgb(255, 196, 50),
            );
            line(vec2(-4., 0.), vec2(0., -4.));
            line(vec2(0., -4.), vec2(4., 0.));
            line(vec2(0., -4.), vec2(0., 4.));
        }
        1 => {
            p.text(
                c,
                Align2::CENTER_CENTER,
                "↻",
                FontId::proportional(21.),
                blue,
            );
        }
        2 => {
            p.circle_stroke(c - vec2(2., 2.), 5., Stroke::new(2_f32, blue));
            line(vec2(2., 2.), vec2(7., 7.));
        }
        3 | 4 => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(15., 14.)),
                1.,
                stroke,
                StrokeKind::Inside,
            );
            for y in [-4., 0., 4.] {
                p.line_segment(
                    [c + vec2(-5., y), c + vec2(5., y)],
                    Stroke::new(
                        2_f32,
                        if icon == 3 {
                            Color32::from_rgb(33, 166, 87)
                        } else {
                            Color32::GRAY
                        },
                    ),
                );
            }
        }
        5 => {
            p.line_segment(
                [c - vec2(5., -5.), c + vec2(6., -6.)],
                Stroke::new(5_f32, Color32::from_rgb(240, 174, 22)),
            );
            line(vec2(-7., 7.), vec2(-5., 5.));
        }
        6 => {
            for n in [-4., 0., 4.] {
                p.line_segment(
                    [c + vec2(-7., n), c + vec2(7., n)],
                    Stroke::new(2_f32, blue),
                );
            }
            line(vec2(-2., -7.), vec2(-2., 7.));
        }
        7 => {
            p.circle_filled(c, 8., blue);
            p.circle_stroke(c, 5., Stroke::new(2_f32, Color32::from_rgb(78, 220, 158)));
            p.circle_filled(c, 2., Color32::WHITE);
        }
        8 | 9 => {
            let y = if icon == 8 { 6. } else { -6. };
            p.add(Shape::convex_polygon(
                vec![c + vec2(-7., y), c + vec2(7., y), c - vec2(0., y)],
                Color32::from_rgb(182, 92, 199),
                stroke,
            ));
        }
        _ => {
            p.circle_filled(c, 8., blue);
            p.text(
                c,
                Align2::CENTER_CENTER,
                "?",
                FontId::proportional(14.),
                Color32::WHITE,
            );
        }
    }
    res.on_hover_text(tip).clicked()
}
impl App {
    pub fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            if tool(ui, 0, "Parent folder") {
                if let Some(p) = self.root.clone().parent() {
                    self.navigate(p)
                }
            }
            if tool(ui, 1, "Refresh") {
                self.navigate(Path::new(&self.address.clone()))
            }
            if tool(ui, 2, "Find in file list") {
                ui.memory_mut(|m| m.request_focus(Id::new("quick-filter")))
            }
            ui.separator();
            ui.add_enabled_ui(!self.scanning(), |ui| {
                self.transport(ui);
                if ui.button("Convert…").clicked() {
                    self.open_convert();
                }
                if ui.button("ReplayGain…").clicked() {
                    self.open_gain();
                }
                self.playing_status(ui);
            });
            ui.separator();
            ui.add_enabled_ui(!self.scanning(), |ui| {
                ui.horizontal(|ui| {
                    if tool(ui, 5, "Edit focused file (F5)") {
                        if let Some(i) = self
                            .songs
                            .iter()
                            .position(|s| Some(&s.path) == self.browser.focus.as_ref())
                        {
                            self.edit_one(i, ui.ctx())
                        } else {
                            self.status = "Click a track first".into()
                        }
                    }
                    if tool(ui, 6, "Edit all supported fields") {
                        self.tab = 1;
                        self.extra = true
                    }
                    if tool(ui, 7, "Online album lookup (F9)") {
                        self.open_web();
                        self.browser.prefs.collapsed = false
                    }
                    ui.separator();
                    for (k, tip) in [(8, "Move focused file up"), (9, "Move focused file down")] {
                        if tool(ui, k, tip) {
                            let rows = self.rows();
                            if let Some(i) = rows.iter().position(|&n| {
                                Some(&self.songs[n].path) == self.browser.focus.as_ref()
                            }) {
                                let j = if k == 8 {
                                    i.saturating_sub(1)
                                } else {
                                    (i + 1).min(rows.len() - 1)
                                };
                                if self.songs[rows[i]].path.parent()
                                    == self.songs[rows[j]].path.parent()
                                {
                                    self.songs.swap(rows[i], rows[j]);
                                    self.browser.manual_order()
                                }
                            }
                        }
                    }
                    ui.menu_button("Track #", |ui| {
                        if ui.button("Sort by disc and track").clicked() {
                            self.browser.manual_order();
                            self.sort_column(10, false);
                            self.sort_column(6, true);
                            ui.close_menu()
                        }
                        if ui.button("Auto number…").clicked() {
                            self.tab = 1;
                            self.number = true;
                            self.browser.prefs.collapsed = false;
                            ui.close_menu()
                        }
                    });
                    if ui.small_button("Reset edits").clicked() {
                        self.reset()
                    }
                    if self.browser.prefs.collapsed && ui.button("Preview").clicked() {
                        self.review()
                    }
                })
            });
        });
    }
}

#[test]
fn capitalization() {
    assert_eq!(change_case("03 - BLUE_ÉCHO", 3), "03 - Blue_Écho");
    assert_eq!(change_case("04 - bLUE hILL", 4), "04 - Blue hill");
}
