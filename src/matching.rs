use super::*;
pub const IMPORT: [usize; 11] = [0, 1, 2, 3, 4, 5, 6, 7, 14, 22, 31];
pub fn values<'a>(a: &'a Album, t: &'a Track) -> [&'a str; IMPORT.len()] {
    [
        &t.artist,
        &t.title,
        &a.name,
        &a.year,
        &a.genre,
        &t.number,
        &t.disc,
        &a.artist,
        &a.copyright,
        &a.label,
        &a.catalog,
    ]
}

#[derive(Clone)]
pub struct Mapping {
    pub open: bool,
    pub fill_only: bool,
    pub fields: [bool; IMPORT.len()],
    pub use_positions: bool,
    pub folder_disc: bool,
}
impl Default for Mapping {
    fn default() -> Self {
        Self {
            open: false,
            fill_only: false,
            fields: [true; IMPORT.len()],
            use_positions: false,
            folder_disc: false,
        }
    }
}
fn number(s: &str) -> Option<u32> {
    s.split('/').next()?.trim().parse().ok()
}
pub fn disc_folder(path: &Path) -> Option<u32> {
    let name = path
        .parent()?
        .file_name()?
        .to_str()?
        .trim()
        .to_ascii_lowercase();
    let n = ["disc", "disk", "cd"]
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix))?
        .trim_start_matches([' ', '-', '_']);
    n.parse::<u32>().ok().filter(|v| *v > 0)
}
impl Mapping {
    pub fn index(&self, s: &Song, order: usize, tracks: &[Track], skip: usize) -> Result<usize> {
        if !self.use_positions {
            return Ok(skip + order);
        }
        let n = number(&s.tags[5])
            .context("Missing track number. Switch to list order or fix numbering.")?;
        let mut disc = number(&s.tags[6]);
        if self.folder_disc {
            if let Some(d) = disc_folder(&s.path) {
                ensure!(
                    s.tags[6].trim().is_empty() || disc == Some(d),
                    "Disc tag and folder disagree. Check {}",
                    s.path.display()
                );
                disc = Some(d);
            }
        }
        let mut matches = tracks.iter().enumerate().skip(skip).filter(|(_, t)| {
            number(&t.number) == Some(n) && disc.is_none_or(|d| number(&t.disc) == Some(d))
        });
        let (i, _) = matches.next().context("No matching track position")?;
        ensure!(
            matches.next().is_none(),
            "Ambiguous track position. Check disc numbers."
        );
        Ok(i)
    }
}
impl App {
    pub fn mapping_dialog(&mut self, ctx: &eg::Context) {
        if !self.mapping.open {
            return;
        }
        let selected: Vec<_> = self.songs.iter().filter(|s| s.selected).collect();
        let seconds: u64 = selected.iter().map(|s| s.secs).sum();
        let title = format!(
            "Match album tracks   •   {} files   •   {}:{:02}   •   {} online tracks",
            selected.len(),
            seconds / 60,
            seconds % 60,
            self.tracks.len().saturating_sub(self.offset)
        );
        dialog(ctx, "match", title, |ui| {
            ui.set_width((ctx.screen_rect().width() - 70.).min(930.));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.mapping.use_positions, false, "List order");
                ui.selectable_value(&mut self.mapping.use_positions, true, "Disc and track #");
                ui.checkbox(&mut self.mapping.fill_only, "Fill empty fields only");
            });
            ui.horizontal_wrapped(|ui| {
                for (i, enabled) in self.mapping.fields.iter_mut().enumerate() {
                    ui.checkbox(enabled, LABEL[IMPORT[i]]);
                }
            });
            ui.separator();
            ui.label("Local file and duration     →     Online track and editable title. Arrows change list order.");
            let mut swap = None;
            let mut seen = std::collections::HashSet::new();
            ScrollArea::vertical()
                .max_height(ctx.screen_rect().height() * 0.52)
                .show(ui, |ui| {
                    for (n, s) in selected.iter().enumerate() {
                        ui.horizontal(|ui| {
                            self.player.preview(ui, &s.path);
                            let name = s.path.file_name().unwrap_or_default().to_string_lossy();
                            ui.add_sized([245., 22.], Label::new(name.as_ref()).truncate())
                                .on_hover_text(name.as_ref());
                            ui.monospace(format!("{}:{:02}", s.secs / 60, s.secs % 60));
                            let Ok(index) = self.mapping.index(s, n, &self.tracks, self.offset)
                            else {
                                ui.colored_label(
                                    ui.visuals().error_fg_color,
                                    "Missing or ambiguous position",
                                );
                                return;
                            };
                            let len = self.tracks.len();
                            let Some(t) = self.tracks.get_mut(index) else {
                                ui.colored_label(ui.visuals().error_fg_color, "No track");
                                return;
                            };
                            if !seen.insert(index) {
                                ui.colored_label(ui.visuals().error_fg_color, "Duplicate match");
                                return;
                            }
                            ui.label(format!("→   {}.{}", t.disc, t.number));
                            ui.add(TextEdit::singleline(&mut t.title).desired_width(225.));
                            if let Some(seconds) = t.seconds {
                                let color = if seconds.abs_diff(s.secs) > 3 {
                                    ui.visuals().warn_fg_color
                                } else {
                                    ui.visuals().text_color()
                                };
                                ui.colored_label(
                                    color,
                                    format!("{}:{:02}", seconds / 60, seconds % 60),
                                );
                            }
                            if !s.tags[1].is_empty() && !s.tags[1].eq_ignore_ascii_case(&t.title) {
                                ui.colored_label(ui.visuals().warn_fg_color, "Title differs");
                            }
                            if !self.mapping.use_positions {
                                if ui
                                    .add_enabled(index > self.offset, Button::new("↑"))
                                    .clicked()
                                {
                                    swap = Some((index, index - 1));
                                }
                                if ui.add_enabled(index + 1 < len, Button::new("↓")).clicked() {
                                    swap = Some((index, index + 1));
                                }
                            }
                        });
                    }
                });
            if let Some((i, j)) = swap {
                self.tracks.swap(i, j);
            }
            ui.separator();
            if ui.button("Back to online lookup").clicked()
                || ui.input(|i| i.key_pressed(Key::Escape))
            {
                self.mapping.open = false;
            }
        });
    }
}
