use super::*;
use library::integrity::digest;
use semver::Version;
use std::{
    io::Read,
    os::unix::fs::{MetadataExt, PermissionsExt},
    process::Command,
};

const API: &str = "https://api.github.com/repos/Bolkarr/GrooveTag/releases?per_page=30";
#[derive(Default)]
pub struct Updater {
    pending: Option<Receiver<Result<Option<(Version, [u8; 32])>>>>,
    installed_hash: Option<[u8; 32]>,
    pub status: String,
    pub installed: bool,
    pub running: Option<(PathBuf, [u8; 32])>,
    path: Option<PathBuf>,
    filename_notice: String,
}
fn image() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("GROOVETAG_IMAGE")?);
    (p.is_absolute() && std::env::var_os("APPIMAGE").as_deref() == Some(p.as_os_str())).then_some(p)
}
fn curl() -> Command {
    let mut c = Command::new("curl");
    c.args([
        "-q",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "-fsSL",
        "--max-redirs",
        "5",
        "--connect-timeout",
        "8",
        "--max-time",
        "120",
        "--user-agent",
        concat!("GrooveTag/", env!("CARGO_PKG_VERSION")),
    ]);
    c
}
fn candidate<'a>(
    list: &'a serde_json::Value,
    current: &Version,
) -> Result<Option<(Version, &'a str)>> {
    let releases = list.as_array().context("Invalid GitHub response")?;
    Ok(releases
        .iter()
        .filter_map(|r| {
            if r["draft"] != false {
                return None;
            }
            let v = Version::parse(r["tag_name"].as_str()?.strip_prefix('v')?).ok()?;
            if v.cmp_precedence(current).is_le()
                || (current.pre.starts_with("rc.")
                    && !v.pre.is_empty()
                    && !v.pre.starts_with("rc."))
                || (current.pre.is_empty() && (r["prerelease"] != false || !v.pre.is_empty()))
            {
                return None;
            }
            let name = format!("GrooveTag-{v}-x86_64.AppImage");
            let asset = r["assets"].as_array()?.iter().find(|a| a["name"] == name)?;
            Some((v, asset["digest"].as_str()?.strip_prefix("sha256:")?))
        })
        .max_by(|a, b| a.0.cmp_precedence(&b.0)))
}
fn header(path: &Path) -> Result<()> {
    let mut b = [0; 11];
    fs::File::open(path)?.read_exact(&mut b)?;
    ensure!(
        &b[..4] == b"\x7fELF" && &b[8..] == b"AI\x02",
        "Expected a type 2 AppImage"
    );
    Ok(())
}
fn install(
    path: &Path,
    tmp: tempfile::NamedTempFile,
    expected: &str,
    original: [u8; 32],
) -> Result<()> {
    let dir = path.parent().context("Missing AppImage directory")?;
    let meta = path.symlink_metadata()?;
    ensure!(
        meta.is_file() && meta.nlink() == 1,
        "Linked AppImages cannot auto-update"
    );
    header(path)?;
    header(tmp.path())?;
    ensure!(
        digest(tmp.path())?
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
            == expected,
        "Update checksum mismatch"
    );
    tmp.as_file()
        .set_permissions(fs::Permissions::from_mode(meta.mode() & 0o777))?;
    tmp.as_file().sync_all()?;
    let mut backup = tempfile::NamedTempFile::new_in(dir)?;
    std::io::copy(&mut fs::File::open(path)?, backup.as_file_mut())?;
    backup
        .as_file()
        .set_permissions(fs::Permissions::from_mode(meta.mode() & 0o777))?;
    backup.as_file().sync_all()?;
    ensure!(
        digest(backup.path())? == original,
        "Current AppImage changed"
    );
    let previous = rollback_path(path, env!("CARGO_PKG_VERSION"), &original);
    if previous.try_exists()? {
        ensure!(
            previous.symlink_metadata()?.is_file() && digest(&previous)? == original,
            "Different rollback copy already exists"
        );
    } else {
        backup.persist_noclobber(&previous)?;
    }
    let folder = fs::File::open(dir)?;
    folder.sync_all()?;
    ensure!(
        path.symlink_metadata()?.ino() == meta.ino() && digest(path)? == original,
        "AppImage changed during download"
    );
    tmp.persist(path)?;
    folder.sync_all()?;
    if let Err(err) = prune(path, &Version::parse(env!("CARGO_PKG_VERSION"))?, true) {
        eprintln!("Earlier rollback retained: {err}");
    }
    Ok(())
}
#[cfg(test)]
use sha2::Digest;
fn check(path: &Path) -> Result<Option<(Version, [u8; 32])>> {
    let current = Version::parse(env!("CARGO_PKG_VERSION"))?;
    check_version(path, current)
}
fn check_version(path: &Path, current: Version) -> Result<Option<(Version, [u8; 32])>> {
    let original = digest(path)?;
    let resp = curl().args(["--max-filesize", "4194304", API]).output()?;
    ensure!(resp.status.success(), "GitHub unavailable");
    let list = serde_json::from_slice(&resp.stdout)?;
    let Some((version, hash)) = candidate(&list, &current)? else {
        return Ok(None);
    };
    let url=format!("https://github.com/Bolkarr/GrooveTag/releases/download/v{version}/GrooveTag-{version}-x86_64.AppImage");
    let file = tempfile::NamedTempFile::new_in(path.parent().context("Invalid path")?)?;
    ensure!(
        curl()
            .args(["--max-filesize", "268435456", "-o"])
            .arg(file.path())
            .arg(&url)
            .status()?
            .success(),
        "Update download failed"
    );
    let bundle = tempfile::NamedTempFile::new()?;
    ensure!(
        curl()
            .args(["--max-filesize", "1048576", "-o"])
            .arg(bundle.path())
            .arg(format!("{url}.sigstore.json"))
            .status()?
            .success(),
        "Missing update signature • current version kept"
    );
    verify_signature(file.path(), bundle.path(), &version)?;
    install(path, file, hash, original)?;
    let installed = digest(path)?;
    ensure!(
        installed
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
            == hash,
        "Installed AppImage checksum mismatch"
    );
    Ok(Some((version, installed)))
}
fn correct(path: &Path, current: &Version) -> Result<Option<PathBuf>> {
    let Some(old) = path
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("GrooveTag-"))
        .and_then(|s| s.strip_suffix("-x86_64.AppImage"))
        .and_then(|v| Version::parse(v).ok())
    else {
        return Ok(None);
    };
    if old.cmp_precedence(current) != std::cmp::Ordering::Less {
        return Ok(None);
    }
    let m = path.symlink_metadata()?;
    ensure!(
        m.is_file() && m.nlink() == 1,
        "Linked AppImage name retained"
    );
    header(path)?;
    let dest = path.with_file_name(format!("GrooveTag-{current}-x86_64.AppImage"));
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    renameat_with(CWD, path, CWD, &dest, RenameFlags::NOREPLACE).context(
        "Could not correct AppImage filename. Check permissions or an existing download",
    )?;
    Ok(Some(dest))
}
fn hex(hash: &[u8; 32]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}
fn rollback_path(image: &Path, version: &str, hash: &[u8; 32]) -> PathBuf {
    let mut name = image.as_os_str().to_owned();
    name.push(format!(".{version}.{}.bak", hex(hash)));
    name.into()
}
// Only manage authenticated legacy binaries and digest-bound rollback names for this installation.
fn prune(image: &Path, current: &Version, clean: bool) -> Result<()> {
    let dir = image.parent().context("No AppImage folder")?;
    let Some(name) = image.file_name().and_then(|n| n.to_str()) else {
        return Ok(());
    };
    if name.ends_with(".bak") {
        return Ok(());
    }
    let standard = name == format!("GrooveTag-{current}-x86_64.AppImage");
    let mut owned = vec![];
    for file in dir.read_dir()? {
        let file = file?;
        let path = file.path();
        let Some(leaf) = path
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_suffix(".bak"))
        else {
            continue;
        };
        let suffix = if standard {
            let Some((v, s)) = leaf
                .strip_prefix("GrooveTag-")
                .and_then(|s| s.split_once("-x86_64.AppImage."))
            else {
                continue;
            };
            if !s.starts_with(&format!("{v}.")) && s != v {
                continue;
            }
            s
        } else {
            let Some(s) = leaf.strip_prefix(name).and_then(|s| s.strip_prefix('.')) else {
                continue;
            };
            s
        };
        let (version, expected) =
            if let Some((v, h)) = suffix.rsplit_once('.').filter(|(_, h)| h.len() == 64) {
                (v, h)
            } else {
                let Some((v, h)) = include_str!("legacy-images.tsv")
                    .lines()
                    .filter_map(|s| s.split_once('\t'))
                    .find(|(v, _)| *v == suffix)
                else {
                    continue;
                };
                (v, h)
            };
        let Ok(v) = Version::parse(version) else {
            continue;
        };
        if v >= *current {
            continue;
        }
        let m = path.symlink_metadata()?;
        if !m.is_file()
            || m.nlink() != 1
            || header(&path).is_err()
            || hex(&digest(&path)?) != expected
        {
            continue;
        }
        owned.push((v, path, m.ino()));
    }
    owned.sort();
    for (_, p, ino) in owned.into_iter().rev().skip(usize::from(!clean)) {
        if p.symlink_metadata()?.ino() == ino {
            fs::remove_file(p)?;
        }
    }
    Ok(())
}
impl Updater {
    pub fn startup(&mut self, prefs: &mut Prefs) {
        let Some(path) = self.path.clone().or_else(image) else {
            return;
        };
        let Ok(hash) = digest(&path) else { return };
        let id = (path.clone(), hash);
        let clean = prefs.clean_image.as_ref() == Some(&id);
        self.running = Some(id);
        if let Err(e) = prune(
            &path,
            &Version::parse(env!("CARGO_PKG_VERSION")).unwrap(),
            clean,
        ) {
            self.filename_notice = format!("Backup cleanup failed • {e}");
        }
    }

    pub fn correct_filename(&mut self) {
        let Some(path) = image() else { return };
        match correct(&path, &Version::parse(env!("CARGO_PKG_VERSION")).unwrap()) {
            Ok(Some(dest)) => {
                self.path = Some(dest);
            }
            Ok(None) => {}
            Err(e) => self.filename_notice = format!("{e:#}"),
        }
    }

    pub fn restart(&self, root: &Path) -> Result<()> {
        let path = self
            .path
            .clone()
            .or_else(image)
            .context("AppImage unavailable")?;
        ensure!(
            path.symlink_metadata()?.is_file() && Some(digest(&path)?) == self.installed_hash,
            "Updated AppImage changed. Restart cancelled."
        );
        let mut command = Command::new(&path);
        for key in ["APPIMAGE", "APPDIR", "GROOVETAG_IMAGE", "ARGV0", "OWD"] {
            command.env_remove(key);
        }
        if let (Some(dir), Some(paths)) = (
            std::env::var_os("APPDIR"),
            std::env::var_os("LD_LIBRARY_PATH"),
        ) {
            command.env(
                "LD_LIBRARY_PATH",
                std::env::join_paths(
                    std::env::split_paths(&paths).filter(|p| !p.starts_with(&dir)),
                )?,
            );
        }
        command
            .arg(root)
            .spawn()
            .context("Cannot restart updated AppImage")?;
        Ok(())
    }
    pub fn start(&mut self) {
        let Some(path) = self.path.clone().or_else(image) else {
            return;
        };
        if self.pending.is_some() || self.installed {
            return;
        }
        self.status = "Checking GitHub…".into();
        let (tx, rx) = channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(check(&path));
        });
    }
    pub fn poll(&mut self, ctx: &eg::Context) {
        let Some(rx) = &self.pending else { return };
        self.status = match rx.try_recv() {
            Ok(Ok(Some((v, hash)))) => {
                self.installed_hash = Some(hash);
                self.installed = true;
                format!("Updated to {v} • Restart when ready")
            }
            Ok(Ok(None)) => "No newer compatible release".into(),
            Ok(Err(e)) => format!("Update unavailable • {e}"),
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(400));
                return;
            }
            Err(_) => "Update check stopped".into(),
        };
        self.pending = None;
    }
    pub fn menu(&mut self, ui: &mut Ui, auto: &mut bool) {
        if image().is_some() {
            ui.checkbox(auto, "Automatically update AppImage on startup");
            if ui
                .add_enabled(
                    self.pending.is_none() && !self.installed,
                    Button::new("Check and install update"),
                )
                .clicked()
            {
                self.start();
            }
            if !self.filename_notice.is_empty() {
                ui.label(&self.filename_notice);
            }
            ui.label(&self.status);
        } else {
            ui.label("Use your package manager or source checkout for updates.");
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn channels() -> Result<()> {
        let list = serde_json::json!([{"tag_name":"v1.1.0-rc.2","draft":false,"prerelease":true,"assets":[{"name":"GrooveTag-1.1.0-rc.2-x86_64.AppImage","digest":"sha256:test"}]}]);
        assert!(candidate(&list, &Version::parse("1.0.0")?)?.is_none());
        assert!(candidate(&list, &Version::parse("1.1.0-rc.1")?)?.is_some());
        assert!(candidate(&list, &Version::parse("1.1.0-rc.3")?)?.is_none());
        Ok(())
    }
    #[test]
    fn verified_replacement() -> Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path().join("test.AppImage");
        let old = b"\x7fELF0000AI\x02old";
        let new = b"\x7fELF0000AI\x02new";
        fs::write(&p, old)?;
        for bad in [true, false] {
            let f = tempfile::NamedTempFile::new_in(d.path())?;
            fs::write(f.path(), new)?;
            let hash = format!("{:x}", sha2::Sha256::digest(new));
            let r = install(&p, f, if bad { "bad" } else { &hash }, digest(&p)?);
            if bad {
                assert!(r.is_err());
                assert_eq!(fs::read(&p)?, old);
            } else {
                r?;
                assert_eq!(fs::read(&p)?, new);
                assert_eq!(
                    fs::read(rollback_path(
                        &p,
                        env!("CARGO_PKG_VERSION"),
                        &sha2::Sha256::digest(old).into()
                    ))?,
                    old
                );
            }
        }
        Ok(())
    }
}

#[test]
#[ignore]
fn live_appimage_upgrade() -> Result<()> {
    let Some(src) = std::env::var_os("GROOVETAG_OLD_TEST_IMAGE") else {
        return Ok(());
    };
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("Test.AppImage");
    fs::copy(src, &path)?;
    let (version, _) = check_version(&path, Version::parse("0.9.0-alpha.1")?)?
        .context("No compatible download")?;
    eprintln!("Installed verified {version} in temporary directory");
    assert_eq!(check_version(&path, version)?, None);
    Ok(())
}

#[test]
fn versioned_filename_is_corrected_without_overwriting() -> Result<()> {
    let t = tempfile::tempdir()?;
    let old = t.path().join("GrooveTag-1.3.0-rc.2-x86_64.AppImage");
    let new = t.path().join("GrooveTag-1.4.1-rc.1-x86_64.AppImage");
    let custom = t.path().join("Music.AppImage");
    let current = Version::parse("1.4.1-rc.1")?;
    fs::write(&old, b"\x7fELF1234AI\x02")?;
    assert_eq!(correct(&old, &current)?, Some(new.clone()));
    fs::write(&old, b"\x7fELF1234AI\x02other")?;
    assert!(correct(&old, &current).is_err());
    assert_eq!(fs::read(&new)?, b"\x7fELF1234AI\x02");
    assert!(correct(&custom, &current)?.is_none());
    Ok(())
}

#[test]
fn restart_rechecks_image_and_passes_album_folder() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("updated image");
    let root = temp.path().join("album path");
    fs::create_dir(&root)?;
    fs::write(&path, "#!/bin/sh\necho ready > \"$1/started\"\n")?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    let updater = Updater {
        path: Some(path.clone()),
        installed_hash: Some(digest(&path)?),
        ..Default::default()
    };
    updater.restart(&root)?;
    for _ in 0..100 {
        if root.join("started").exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(root.join("started").exists());
    fs::write(path, "changed")?;
    assert!(updater.restart(&root).is_err());
    Ok(())
}

#[test]
fn rollback_lifecycle() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let image = tmp.path().join("GrooveTag-1.5.0-x86_64.AppImage");
    let data = b"\x7fELF0000AI\x02old";
    let hash = sha2::Sha256::digest(data).into();
    let old = rollback_path(
        &tmp.path().join("GrooveTag-1.3.0-x86_64.AppImage"),
        "1.3.0",
        &hash,
    );
    let last = rollback_path(
        &tmp.path().join("GrooveTag-1.4.0-x86_64.AppImage"),
        "1.4.0",
        &hash,
    );
    let other = rollback_path(&image, "1.0.0", &hash);
    for path in [&image, &old, &last, &other] {
        fs::write(path, data)?;
    }
    let user = tmp
        .path()
        .join("GrooveTag-1.4.4-rc.1-x86_64.AppImage.1.4.4-rc.1.bak");
    fs::write(&user, data)?;
    let v = Version::parse("1.5.0")?;
    prune(&image, &v, false)?;
    assert!(!old.exists() && last.exists());
    prune(&image, &v, false)?;
    assert!(last.exists());
    prune(&image, &v, true)?;
    assert!(!last.exists() && user.exists() && image.exists() && other.exists());
    Ok(())
}

const VERIFIER_HASH: &str = "51c91de4d1a42872db0067b48518175e8cb08f6c1d53c21bdc8cb1c552f53afe";
fn trusted_tool(path: &Path) -> Result<bool> {
    let meta = path.symlink_metadata()?;
    Ok(meta.is_file()
        && meta.nlink() == 1
        && meta.len() == 147611357
        && digest(path)?
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
            == VERIFIER_HASH)
}
fn verifier() -> Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let cache = library::cache::location().context("No user cache for signature verification")?;
    let dir = cache.parent().unwrap();
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let m = dir.symlink_metadata()?;
    ensure!(
        m.is_dir() && m.mode() & 0o077 == 0,
        "Signature verification needs a private cache directory"
    );
    let path = dir.join("cosign-3.1.7");
    if !path.try_exists()? {
        let tmp = tempfile::NamedTempFile::new_in(dir)?;
        ensure!(curl().args(["--max-time","600","--max-filesize","147611357","-o"]).arg(tmp.path()).arg("https://github.com/sigstore/cosign/releases/download/v3.1.7/cosign-linux-amd64").status()?.success()&&trusted_tool(tmp.path())?,"Unable to authenticate signature verifier");
        tmp.as_file()
            .set_permissions(fs::Permissions::from_mode(0o700))?;
        tmp.persist_noclobber(&path)?;
    }
    ensure!(
        trusted_tool(&path)?,
        "Untrusted signature verifier. Clear the cached cosign-3.1.7 binary."
    );
    Ok(path)
}
fn verify_signature(file: &Path, bundle: &Path, version: &Version) -> Result<()> {
    let identity = format!(
        "https://github.com/Bolkarr/GrooveTag/.github/workflows/appimage.yml@refs/tags/v{version}"
    );
    let result = Command::new(verifier()?)
        .args(["verify-blob", "--bundle"])
        .arg(bundle)
        .args([
            "--certificate-identity",
            &identity,
            "--certificate-oidc-issuer",
            "https://token.actions.githubusercontent.com",
        ])
        .arg(file)
        .output()?;
    ensure!(
        result.status.success(),
        "Release signature verification failed • current version kept"
    );
    Ok(())
}

#[test]
fn restart_only_after_successful_install() {
    let mut u = Updater::default();
    let ctx = eg::Context::default();
    assert!(!u.installed);
    for result in [
        Ok(None),
        Err(anyhow::anyhow!("signature rejected")),
        Ok(Some((Version::new(2, 1, 0), [7; 32]))),
    ] {
        let (tx, rx) = channel();
        let installed = matches!(result, Ok(Some(_)));
        tx.send(result).unwrap();
        u.pending = Some(rx);
        u.poll(&ctx);
        assert_eq!(u.installed, installed);
        assert_eq!(u.installed_hash.is_some(), installed);
    }
}
