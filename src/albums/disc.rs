// Offset-zero checks for one continuous audio CD. No disc data is submitted.
use super::*;
use quick_xml::{events::Event, Reader};
use std::{io::Read, process::Stdio};

fn ids(toc: &[u32]) -> [u32; 3] {
    let n = toc.len() - 1;
    let sum = toc[..n]
        .iter()
        .map(|x| {
            (x / 75 + 2)
                .to_string()
                .bytes()
                .map(|b| u32::from(b - b'0'))
                .sum::<u32>()
        })
        .sum::<u32>();
    [
        toc.iter().sum(),
        toc.iter()
            .enumerate()
            .map(|(i, x)| (*x).max(1) * (i as u32 + 1))
            .sum(),
        ((sum % 255) << 24) | ((toc[n] / 75) << 8) | n as u32,
    ]
}
fn accurate(data: &[u8], toc: &[u32], sums: &[[u32; 2]]) -> Result<String> {
    let n = sums.len();
    let size = 13 + n * 9;
    ensure!(
        !data.is_empty() && data.len() % size == 0,
        "Invalid AccurateRip response"
    );
    let id = ids(toc);
    let mut best = 0;
    let mut seen = false;
    for row in data.chunks_exact(size) {
        if row[0] as usize != n
            || !row[1..13]
                .chunks_exact(4)
                .zip(id)
                .all(|(bytes, v)| bytes == v.to_le_bytes())
        {
            continue;
        }
        seen = true;
        for version in 0..2 {
            let hits = row[13..]
                .chunks_exact(9)
                .zip(sums)
                .filter(|(r, h)| r[0] > 0 && h[version] != 0 && r[1..5] == h[version].to_le_bytes())
                .count();
            best = best.max(hits);
        }
    }
    ensure!(seen, "No exact disc ID");
    Ok(format!("{best}/{n} tracks match in best pressing"))
}
fn ctdb(data: &[u8], toc: &str, crc: u32) -> Result<String> {
    let mut xml = Reader::from_reader(data);
    let mut found = false;
    let mut confidence = 0u32;
    loop {
        match xml.read_event()? {
            Event::Empty(e) | Event::Start(e) if e.local_name().as_ref() == b"entry" => {
                let mut attrs = BTreeMap::new();
                for attr in e.attributes() {
                    let a = attr?;
                    attrs.insert(
                        a.key.as_ref().to_vec(),
                        String::from_utf8(a.value.into_owned())?,
                    );
                }
                let get = |key: &[u8]| attrs.get(key).map(String::as_str).unwrap_or("");
                if get(b"toc") != toc || get(b"stride") != "5880" {
                    continue;
                }
                found = true;
                if u32::from_str_radix(get(b"crc32"), 16)? == crc {
                    confidence = confidence.max(get(b"confidence").parse()?);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    ensure!(found, "No exact disc layout");
    Ok(if confidence == 0 {
        "No zero-offset match".into()
    } else {
        format!("Disc CRC matches • confidence {confidence}")
    })
}
fn lookup(toc: &[u32], sums: &[[u32; 2]], crc: u32) -> String {
    let [a, b, c] = ids(toc);
    let url=format!("https://www.accuraterip.com/accuraterip/{:x}/{:x}/{:x}/dBAR-{:03}-{a:08x}-{b:08x}-{c:08x}.bin",a&15,(a>>4)&15,(a>>8)&15,sums.len());
    let ar = online::fetch(&url, None).and_then(|data| accurate(&data, toc, sums));
    let layout = toc.iter().map(u32::to_string).collect::<Vec<_>>().join(":");
    let url = format!(
        "https://db.cuetools.net/lookup2.php?version=3&ctdb=1&fuzzy=0&metadata=none&toc={layout}"
    );
    let ct = online::fetch(&url, None).and_then(|data| ctdb(&data, &layout, crc));
    let label = |v: Result<String>| v.unwrap_or_else(|e| format!("Unavailable • {e}"));
    format!("AccurateRip • {}    CTDB • {}    Zero offset only. Other pressings or drive offsets may differ.",label(ar),label(ct))
}
fn hashes(bytes: &[u8], start: usize, first: bool, last: bool, len: usize, sums: &mut [u32; 2]) {
    for (i, frame) in bytes.chunks_exact(4).enumerate() {
        let n = i + start + 1;
        if first && n < 2940 || last && n > len - 2940 {
            continue;
        }
        let v = u64::from(u32::from_le_bytes(frame.try_into().unwrap())) * n as u64;
        sums[0] = sums[0].wrapping_add(v as u32);
        sums[1] = sums[1]
            .wrapping_add(v as u32)
            .wrapping_add((v >> 32) as u32);
    }
}
fn calculate(
    files: &[(PathBuf, [u64; 4])],
    active: impl Fn() -> bool,
) -> Result<(Vec<u32>, Vec<[u32; 2]>, u32)> {
    ensure!((1..=99).contains(&files.len()), "Expected 1–99 tracks");
    let mut toc = vec![0u32];
    for (p, version) in files {
        ensure!(active(), "Cancelled");
        ensure!(stamp(p)? == *version, "File changed • rescan first");
        let s = convert::probe(p)?;
        ensure!(
            s.codec == "flac" && s.bits == 16 && s.channels == 2 && s.rate == 44100,
            "Requires stereo 16-bit 44.1 kHz FLAC"
        );
        let len = s.declared_samples.context("Missing FLAC sample count")?;
        ensure!(
            len % 588 == 0 && (588 * 75..=588 * 450000).contains(&len),
            "Track must be CD-sector aligned"
        );
        let end = toc.last().unwrap() + (len / 588) as u32;
        ensure!(end <= 450000, "Disc exceeds 100 minutes");
        toc.push(end);
    }
    let size = *toc.last().unwrap() as usize * 588;
    let mut crc = crc32fast::Hasher::new();
    let mut sums = vec![];
    let mut buf = vec![0u8; 65536];
    for (i, (p, _)) in files.iter().enumerate() {
        let len = (toc[i + 1] - toc[i]) as usize * 588;
        let mut sum = [0; 2];
        let errors = tempfile::tempfile()?;
        let mut child = convert::ffmpeg(p)
            .args(["-c:a", "pcm_s16le", "-f", "s16le", "pipe:1"])
            .stdout(Stdio::piped())
            .stderr(errors.try_clone()?)
            .spawn()?;
        let result = (|| -> Result<()> {
            let mut audio = child.stdout.take().unwrap();
            let mut pos = 0;
            while pos < len {
                ensure!(active(), "Cancelled");
                let n = (len - pos).min(buf.len() / 4);
                let bytes = &mut buf[..n * 4];
                audio.read_exact(bytes)?;
                hashes(bytes, pos, i == 0, i + 1 == files.len(), len, &mut sum);
                let start = toc[i] as usize * 588 + pos;
                let lo = 5880usize.saturating_sub(start);
                let hi = (size - 5880 - size % 5880).saturating_sub(start).min(n);
                if hi > lo {
                    crc.update(&bytes[lo * 4..hi * 4]);
                }
                pos += n;
            }
            ensure!(
                audio.read(&mut buf)? == 0,
                "Unexpected audio past declared track length"
            );
            Ok(())
        })();
        if result.is_err() {
            let _ = child.kill();
        }
        let status = child.wait()?;
        result?;
        ensure!(
            status.success() && errors.metadata()?.len() == 0,
            "Disc decode failed"
        );
        sums.push(sum);
    }
    for (p, v) in files {
        ensure!(stamp(p)? == *v, "File changed during disc analysis");
    }
    Ok((toc, sums, crc.finalize()))
}
fn inputs(a: &Album) -> Result<Vec<(PathBuf, [u64; 4])>> {
    let mut rows = a.rows.iter().collect::<Vec<_>>();
    rows.sort_by_key(|r| r.track);
    ensure!(
        !rows.is_empty()
            && rows
                .iter()
                .enumerate()
                .all(|(i, r)| r.track == Some(i as u32 + 1)
                    && r.disc == rows[0].disc
                    && r.tracks.is_none_or(|n| n as usize == rows.len())),
        "Choose a complete, consecutively numbered single disc"
    );
    Ok(rows
        .iter()
        .map(|r| (r.song.path.clone(), r.song.version))
        .collect())
}
pub(super) struct Check {
    rx: Receiver<String>,
    _active: std::sync::Arc<()>,
}
pub(super) fn controls(ui: &mut Ui, a: &Album, pending: &mut Option<Check>, notice: &mut String) {
    if let Some(rx) = pending {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(180));
        match rx.rx.try_recv() {
            Ok(s) => {
                *notice = s;
                *pending = None
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                *notice = "Disc check stopped".into();
                *pending = None
            }
            _ => {}
        }
    }
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(pending.is_none(), Button::new("Check CD online"))
            .clicked()
        {
            match inputs(a) {
                Err(e) => *notice = e.to_string(),
                Ok(files) => {
                    let (tx, rx) = channel();
                    let active = std::sync::Arc::new(());
                    let weak = std::sync::Arc::downgrade(&active);
                    *pending = Some(Check {
                        rx,
                        _active: active,
                    });
                    *notice = "Checking CD samples…".into();
                    std::thread::spawn(move || {
                        let msg = match calculate(&files, || weak.strong_count() > 0) {
                            Ok(_) if weak.strong_count() == 0 => return,
                            Ok((toc, sums, crc)) => lookup(&toc, &sums, crc),
                            Err(e) => format!("{e:#}"),
                        };
                        let _ = tx.send(msg);
                    });
                }
            }
        }
        if pending.is_some() && ui.button("Cancel check").clicked() {
            *pending = None;
            *notice = "Cancelled".into();
        }
        ui.small(
            "Sends disc layout to AccurateRip and CTDB • One complete stereo CD in 16-bit FLAC",
        );
    });
    if !notice.is_empty() {
        ui.add(Label::new(&*notice).truncate())
            .on_hover_text(&*notice);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_checksums() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut files = vec![];
        for i in 0..2u32 {
            let samples: Vec<u8> = (i * 44100..(i + 1) * 44100)
                .flat_map(|x| (x * 7919).to_le_bytes())
                .collect();
            let raw = tmp.path().join("samples.raw");
            fs::write(&raw, samples)?;
            let song = tmp.path().join(format!("{i}.flac"));
            ensure!(
                std::process::Command::new("ffmpeg")
                    .args(["-v", "error", "-f", "s16le", "-ar", "44100", "-ac", "2", "-i"])
                    .arg(raw)
                    .arg(&song)
                    .status()?
                    .success(),
                "Fixture failed"
            );
            files.push((song.clone(), stamp(&song)?));
        }
        let (toc, sums, crc) = calculate(&files, || true)?;
        // Independent integer sums and zlib CRC32 over the reference sample sequence.
        assert_eq!(toc, [0, 75, 150]);
        assert_eq!(sums, [[0x9f6e77c4, 0xa2923a7b], [0x77853508, 0x7e2dd2c5]]);
        assert_eq!(crc, 0xe6575b85);
        let mut raw = vec![2];
        for n in ids(&toc) {
            raw.extend(n.to_le_bytes());
        }
        for pair in &sums {
            raw.push(3);
            raw.extend(pair[1].to_le_bytes());
            raw.extend([0; 4]);
        }
        assert!(accurate(&raw, &toc, &sums)?.starts_with("2/2"));
        raw[14] ^= 1;
        assert!(accurate(&raw, &toc, &sums)?.starts_with("1/2"));
        assert!(accurate(&raw[..14], &toc, &sums).is_err());
        let xml=br#"<ctdb><entry toc="0:75:150" stride="5880" crc32="e6575b85" confidence="5"/></ctdb>"#;
        assert!(ctdb(xml, "0:75:150", crc)?.contains("confidence 5"));
        assert!(ctdb(xml, "0:75:150", crc ^ 1)?.starts_with("No "));
        assert!(ctdb(xml, "0:74:150", crc).is_err());
        Ok(())
    }
    #[test]
    #[ignore]
    fn live_cd_catalogs() {
        // Public pressing metadata. This checks the catalog protocol, not a local rip.
        let toc = [
            33, 19580, 33305, 48850, 64353, 77190, 112228, 126145, 138560, 156740, 167713, 172685,
            178140, 186970, 193838, 201103, 211590, 213335,
        ];
        assert_eq!(ids(&toc), [2302358, 28141350, 4211809297]);
        let values = [
            0xc9c57c5b, 0x7cd64774, 0xe23f130f, 0x1aca4f1, 0x34d5ad43, 0x4d9c18a7, 0x57cc61ba,
            0x938057a9, 0xe5f65e1b, 0x2a6e7ee4, 0xf6847c6d, 0xe65dba2a, 0xa2c48615, 0x69887de2,
            0x9011e026, 0x6b69116c, 0x6be61c2,
        ];
        let result = lookup(&toc, &values.map(|v| [v, 0]), 0x607aba83);
        eprintln!("{result}");
        assert!(result.contains("17/17") && result.contains("Disc CRC matches"));
    }
}
