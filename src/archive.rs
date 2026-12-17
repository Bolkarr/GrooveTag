use super::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
#[derive(Default)]
pub struct Archive {
    pub open: bool,
    path: String,
    rules: String,
    field: usize,
    report: String,
    filter: String,
    notice: String,
    history: Vec<PathBuf>,
    pending: std::collections::HashSet<PathBuf>,
    confirm: bool,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Record {
    path: PathBuf,
    dest: PathBuf,
    before: Vec<String>,
    after: Vec<String>,
}
pub fn journal(root: &Path, jobs: &[Job], art: bool) -> Result<PathBuf> {
    let dir = root.join(".groovetag-backups");
    if !dir.exists() {
        fs::create_dir(&dir)?;
    }
    ensure!(dir.symlink_metadata()?.is_dir(), "Unsafe backup directory");
    let mut file = tempfile::Builder::new()
        .prefix(&format!(
            "{}-{}-",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_secs(),
            if art || jobs.iter().any(|j| j.target.is_some()) {
                "art"
            } else {
                "tags"
            }
        ))
        .suffix(".journal")
        .tempfile_in(dir)?;
    let rows: Vec<_> = jobs
        .iter()
        .map(|j| Record {
            path: j.song.path.clone(),
            dest: j.dest.clone(),
            before: j.song.tags.to_vec(),
            after: j.tags.to_vec(),
        })
        .collect();
    serde_json::to_writer(&mut file, &rows)?;
    file.as_file().sync_all()?;
    let (_, path) = file.keep()?;
    Ok(path)
}
pub fn export(p: &Path, data: &[u8]) -> Result<()> {
    let mut f = tempfile::NamedTempFile::new_in(p.parent().context("Choose an output file")?)?;
    f.write_all(data)?;
    f.as_file().sync_all()?;
    f.persist_noclobber(p)?;
    Ok(())
}
fn cleanup(s: &str, rules: &str) -> Result<String> {
    let mut s = s.to_owned();
    for line in rules.lines().filter(|x| !x.trim().is_empty()) {
        s = match line {
            "spaces" => s.split_whitespace().collect::<Vec<_>>().join(" "),
            "trim" => s.trim().to_string(),
            "upper" => s.to_uppercase(),
            "lower" => s.to_lowercase(),
            "title" => s
                .split_whitespace()
                .map(|w| {
                    let mut c = w.chars();
                    format!(
                        "{}{}",
                        c.next().unwrap().to_uppercase(),
                        c.as_str().to_lowercase()
                    )
                })
                .collect::<Vec<_>>()
                .join(" "),
            _ => {
                let (a, b) = line
                    .split_once("=>")
                    .context("Expected find=>replacement")?;
                ensure!(!a.is_empty(), "Empty search");
                if let Some(r) = a.strip_prefix("re:") {
                    regex::Regex::new(r)?.replace_all(&s, b).into_owned()
                } else {
                    s.replace(a, b)
                }
            }
        };
    }
    Ok(s)
}
fn csv_data(rows: &[&Song]) -> Result<Vec<u8>> {
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record(std::iter::once("Path").chain(LABEL))?;
    for s in rows {
        w.write_record(
            std::iter::once(s.path.to_str().context("Non-UTF8 path")?)
                .chain(s.tags.iter().map(String::as_str)),
        )?;
    }
    Ok(w.into_inner()?)
}
type Table = BTreeMap<PathBuf, BTreeMap<String, String>>;
fn parse(bytes: &[u8]) -> Result<Table> {
    let mut reader = csv::Reader::from_reader(bytes);
    let h = reader.headers()?.clone();
    ensure!(
        h.get(0) == Some("Path")
            && h.len() > 1
            && h.iter().skip(1).all(|x| LABEL.contains(&x))
            && h.iter().collect::<HashSet<_>>().len() == h.len(),
        "Use Path first and unique GrooveTag column names"
    );
    let mut table = Table::new();
    for row in reader.records() {
        let row = row?;
        ensure!(
            table
                .insert(
                    row[0].into(),
                    h.iter()
                        .zip(row.iter())
                        .skip(1)
                        .map(|(k, v)| (k.into(), v.into()))
                        .collect()
                )
                .is_none(),
            "Duplicate path"
        );
    }
    Ok(table)
}
fn audit(rows: &[&Song]) -> String {
    let mut result = format!(
        "{} files • {} seconds • {} MiB\n",
        rows.len(),
        rows.iter().map(|s| s.secs).sum::<u64>(),
        rows.iter().map(|s| s.bytes).sum::<u64>() >> 20
    );
    let mut titles = HashSet::new();
    let mut albums = BTreeMap::new();
    for s in rows {
        let t = &s.tags;
        for i in [0, 1, 2, 3, 5] {
            if t[i].trim().is_empty() {
                result += &format!("Missing {} — {}\n", LABEL[i], s.path.display());
            }
        }
        if !t[1].is_empty() && !titles.insert((t[0].to_lowercase(), t[1].to_lowercase(), s.secs)) {
            result += &format!("Possible duplicate — {}\n", s.path.display());
        }
        let key = (s.path.parent(), &t[6]);
        let (name, year, nums) = albums.entry(key).or_insert((&t[2], &t[3], HashSet::new()));
        if *name != &t[2] || *year != &t[3] {
            result += &format!("Album/year differs — {}\n", s.path.display());
        }
        if let Ok(n) = t[5].split('/').next().unwrap().parse::<u16>() {
            if !nums.insert(n) {
                result += &format!("Repeated track {n} — {}\n", s.path.display());
            }
        }
    }
    for ((_, disc), (album, _, nums)) in albums {
        for n in 1..nums.iter().max().copied().unwrap_or(0) {
            if !nums.contains(&n) {
                result += &format!("{album} disc {disc} missing track {n}\n");
            }
        }
    }
    result
}
impl App {
    pub fn open_recovery(&mut self) {
        let mut a = Archive {
            open: true,
            ..Default::default()
        };
        a.notice = match self.archive_action(&mut a, "History") {
            Err(e) => e.to_string(),
            Ok(()) => "Select a pending journal and choose View backups.".into(),
        };
        self.archive = a;
    }
    fn archive_action(&mut self, a: &mut Archive, cmd: &str) -> Result<()> {
        let p = self.root.join(&a.path);
        let rows: Vec<_> = self.songs.iter().filter(|s| s.selected).collect();
        match cmd {
            "Save rules" => return export(&p, a.rules.as_bytes()),
            "Load rules" => {
                a.rules = fs::read_to_string(p)?;
                return Ok(());
            }
            "History" => {
                a.history.clear();
                a.pending.clear();
                let dir = self.root.join(".groovetag-backups");
                ensure!(dir.symlink_metadata()?.is_dir(), "Invalid folder");
                for e in dir.read_dir()? {
                    let e = e?;
                    if e.file_type()?.is_file()
                        && e.path().extension().is_some_and(|x| x == "journal")
                    {
                        if e.path().with_extension("pending").exists() {
                            a.pending.insert(e.path());
                        }
                        a.history.push(e.path());
                    }
                }
                a.history.sort();
                a.history.reverse();
                return Ok(());
            }
            "View backups" => {
                ensure!(a.history.contains(&p), "Select a pending journal");
                a.report = recovery::report(&p)?;
                return Ok(());
            }
            "Mark reviewed" => {
                ensure!(
                    a.confirm
                        && a.history.contains(&p)
                        && p.parent() == Some(self.root.join(".groovetag-backups").as_path())
                        && p.parent().unwrap().symlink_metadata()?.is_dir(),
                    "Select a pending journal and confirm removal of its marker"
                );
                fs::remove_file(p.with_extension("pending"))?;
                a.pending.remove(&p);
                self.browser.recovery_notice = recovery::pending(&self.root);
                a.confirm = false;
                return Ok(());
            }
            "Remove journal" => {
                ensure!(
                    !p.with_extension("pending").try_exists()?,
                    "Review recovery files first"
                );
                ensure!(
                    a.confirm
                        && a.history.contains(&p)
                        && p.parent() == Some(self.root.join(".groovetag-backups").as_path())
                        && p.parent().unwrap().symlink_metadata()?.is_dir(),
                    "Choose a listed journal and confirm"
                );
                fs::remove_file(&p)?;
                a.confirm = false;
                a.history.retain(|x| x != &p);
                return Ok(());
            }
            _ => {}
        }
        ensure!(!rows.is_empty(), "Check files first");
        let mut data = Table::new();
        match cmd {
            "Audit" => {
                a.report = audit(&rows);
                return Ok(());
            }
            "CSV" => return export(&p, &csv_data(&rows)?),
            "JSON backup" => {
                return export(&p, &serde_json::to_vec_pretty(&parse(&csv_data(&rows)?)?)?)
            }
            "Text" | "HTML" => {
                let mut out = String::new();
                for s in rows {
                    let t = &s.tags;
                    out += &format!(
                        "{} — {} ({}) • {}. {} [{}s]\n",
                        t[0], t[2], t[3], t[5], t[1], s.secs
                    );
                }
                if cmd == "HTML" {
                    out=format!("<!doctype html><meta charset=utf-8><title>Music catalog</title><pre>{}</pre>",out.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;"));
                }
                return export(&p, out.as_bytes());
            }
            "Import CSV" => data = parse(&fs::read(p)?)?,
            "Restore JSON" => data = serde_json::from_slice(&fs::read(p)?)?,
            "Resume" | "Restore journal" => {
                ensure!(a.history.contains(&p), "Choose a history entry");
                let records: Vec<Record> = serde_json::from_slice(&fs::read(&p)?)?;
                ensure!(
                    !p.file_name().unwrap().to_string_lossy().contains("-art-")
                        && records.iter().all(|r| r.path == r.dest),
                    "Only tag-only batches can resume or restore here"
                );
                let index: HashMap<_, _> = rows.iter().map(|s| (&s.path, *s)).collect();
                for r in records {
                    let s = index
                        .get(&r.path)
                        .context("Check every original file in this batch")?;
                    ensure!(
                        [77, LABEL.len()].contains(&r.before.len())
                            && r.after.len() == r.before.len()
                            && (s.tags[..r.before.len()] == r.before
                                || s.tags[..r.after.len()] == r.after),
                        "Conflicting edits — {}",
                        r.path.display()
                    );
                    data.insert(
                        r.path,
                        LABEL
                            .map(String::from)
                            .into_iter()
                            .zip(if cmd == "Resume" { r.after } else { r.before })
                            .collect(),
                    );
                }
            }
            _ => {}
        }
        ensure!(self.cover.is_none(), "Reset queued artwork first");
        let mut jobs = vec![];
        for s in rows {
            let mut tags = s.tags.clone();
            if cmd == "Preview cleanup" {
                tags[a.field] = cleanup(&tags[a.field], &a.rules)?;
            } else if let Some(fields) = data.remove(&s.path) {
                for (k, v) in fields {
                    tags[LABEL
                        .iter()
                        .position(|x| *x == k)
                        .context("Unknown field")?] = v;
                }
            } else {
                continue;
            }
            if tags != s.tags {
                jobs.push(Job {
                    target: None,
                    song: s.clone(),
                    dest: s.path.clone(),
                    tags,
                });
            }
        }
        ensure!(data.is_empty(), "Some paths are missing or unchecked");
        ensure!(!jobs.is_empty(), "No changes needed");
        validate(&self.root, &jobs)?;
        self.jobs = jobs;
        a.open = false;
        Ok(())
    }
    pub fn archive_dialog(&mut self, ctx: &eg::Context) {
        if !self.archive.open {
            return;
        }
        let mut a = std::mem::take(&mut self.archive);
        dialog(ctx, "archive", "Archive tools".into(), |ui| {
            ui.set_width(730.);
            ui.label("Checked files only • Paths relative to the open folder • Exports require a new filename");
            ui.horizontal(|ui| {
                ui.label("File");
                ui.add_sized([635., 22.], TextEdit::singleline(&mut a.path));
            });
            let mut cmd = "";
            ui.horizontal_wrapped(|ui| {
                ui.strong("Export");
                for x in [
                    "CSV",
                    "JSON backup",
                    "Text",
                    "HTML",
                    "Audit",
                    "Import CSV",
                    "Restore JSON",
                ] {
                    if ui.button(x).clicked() {
                        cmd = x;
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ComboBox::from_id_salt("cleanup")
                    .selected_text(LABEL[a.field])
                    .show_ui(ui, |ui| {
                        for (i, k) in LABEL.iter().enumerate() {
                            ui.selectable_value(&mut a.field, i, *k);
                        }
                    });
                for x in ["Preview cleanup", "Save rules", "Load rules"] {
                    if ui.button(x).clicked() {
                        cmd = x;
                    }
                }
            });
            if !a.pending.is_empty() {
                ui.horizontal(|ui| {
                    for x in ["View backups", "Mark reviewed"] {
                        if ui.button(x).clicked() {
                            cmd = x;
                        }
                    }
                    ui.label("Mark reviewed clears only the interruption marker.");
                });
            }
            ui.label("One per line • trim, spaces, lower, upper, title, find=>replace or re:pattern=>replace");
            ui.add(
                TextEdit::multiline(&mut a.rules)
                    .desired_width(700.)
                    .desired_rows(3),
            );
            ui.horizontal(|ui| {
                for x in ["History", "Resume", "Restore journal"] {
                    if ui.button(x).clicked() {
                        cmd = x;
                    }
                }
                ui.checkbox(&mut a.confirm, "Confirm removal");
                if ui.button("Remove journal").clicked() {
                    cmd = "Remove journal";
                }
            });
            ui.horizontal(|ui| {
                ui.label("Filter history and audit");
                ui.text_edit_singleline(&mut a.filter);
            });
            ScrollArea::vertical().max_height(145.).show(ui, |ui| {
                for p in &a.history {
                    let name = format!(
                        "{}{}",
                        if a.pending.contains(p) {
                            "Pending • "
                        } else {
                            ""
                        },
                        p.file_name().unwrap().to_string_lossy()
                    );
                    if name.contains(&a.filter)
                        && ui
                            .selectable_label(a.path == p.to_string_lossy(), name)
                            .clicked()
                    {
                        a.path = p.display().to_string();
                        a.confirm = false;
                    }
                }
                for line in a.report.lines().filter(|l| l.contains(&a.filter)) {
                    ui.label(line);
                }
            });
            if !cmd.is_empty() {
                a.notice = match self.archive_action(&mut a, cmd) {
                    Ok(()) => format!("{cmd} complete"),
                    Err(e) => format!("{e:#}"),
                };
            }
            ui.horizontal(|ui| {
                if ui.button("Close").clicked() {
                    a.open = false;
                }
                ui.label(&a.notice);
            });
        });
        self.archive = a;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules() {
        let s = cleanup("  hÉLLo  123 ", "spaces\nre:[0-9]+=>world\ntitle").unwrap();
        assert_eq!(s, "Héllo World");
        assert_eq!(cleanup(&s, "spaces\ntitle").unwrap(), s);
    }
    #[test]
    fn csv_paths() {
        assert!(parse(b"Path,Title\na,b\na,c").is_err());
        assert_eq!(
            parse(b"Path,Title\na,\"b,c\"").unwrap()[Path::new("a")]["Title"],
            "b,c"
        );
    }
}
#[test]
fn interrupted_batch() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let mut app = App {
        root: root.into(),
        ..Default::default()
    };
    let mut a = Archive::default();
    for name in ["a.flac", "b.flac"] {
        let path = root.join(name);
        ensure!(
            std::process::Command::new("ffmpeg")
                .args(["-v", "error", "-f", "lavfi", "-i", "sine=duration=0.1"])
                .arg(&path)
                .status()?
                .success(),
            "fixture"
        );
        let song = read(&path)?;
        let mut tags = song.tags.clone();
        tags[1] = "New".into();
        app.jobs.push(Job {
            target: None,
            song,
            dest: path,
            tags,
        });
    }
    journal(root, &app.jobs, false)?;
    apply(root, &app.jobs[0], None)?;
    app.archive_action(&mut a, "History")?;
    a.path = a.history[0].display().to_string();
    for (cmd, count) in [("Resume", 1), ("Restore journal", 2)] {
        app.songs.clear();
        scan(root, false, &mut app.songs, &mut 0, &|_, _| true)?;
        for s in &mut app.songs {
            s.selected = true;
        }
        app.archive_action(&mut a, cmd)?;
        assert_eq!(app.jobs.len(), count);
        for job in &app.jobs {
            apply(root, job, None)?;
            assert_eq!(
                read(&job.dest)?.tags[1],
                if count == 1 { "New" } else { "" }
            );
        }
    }
    Ok(())
}

// The automation interface deliberately exposes only the same read-only preview as Archive tools.
pub fn preview_cli() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(2).collect();
    ensure!(
        args.len() == 3,
        "Usage: groovetag --preview-rules FOLDER FIELD RULES.txt"
    );
    let root = PathBuf::from(&args[0]).canonicalize()?;
    let k = LABEL
        .iter()
        .position(|v| v.eq_ignore_ascii_case(&args[1].to_string_lossy()))
        .context("Unknown tag field")?;
    let rules = fs::read_to_string(&args[2])?;
    cleanup("", &rules)?;
    let mut songs = vec![];
    let mut skipped = 0;
    scan(&root, true, &mut songs, &mut skipped, &|_, _| true)?;
    songs.sort_by(|a, b| a.path.cmp(&b.path));
    let mut stdout = std::io::stdout().lock();
    for s in songs {
        let before = &s.tags[k];
        let after = cleanup(before, &rules)?;
        if *before != after {
            serde_json::to_writer(
                &mut stdout,
                &serde_json::json!({"path":s.path,"field":LABEL[k],"before":before,"after":after}),
            )?;
            writeln!(stdout)?;
        }
    }
    ensure!(
        skipped == 0,
        "Skipped {skipped} unreadable entries. Preview is incomplete."
    );
    Ok(())
}
