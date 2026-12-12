//! The update of the dclean binary from the latest GitHub release: `dclean update`, the notice of
//! the CLI, and the update in the background of `dclean web` and the TUI. The desktop app updates
//! through the Tauri updater instead.

use std::fs::{self, DirBuilder};
use std::io;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process;
use std::thread;

use semver::Version;
use sha2::{Digest, Sha256};

use crate::{App, AppError, Event};

const REPO: &str = "d0whc3r/dclean";

/// Replaces `https://github.com/d0whc3r/dclean` in every update URL, so a test can serve a fake
/// release from a local server.
const BASE_ENV: &str = "DCLEAN_UPDATE_BASE";

/// The target triple of the Linux release archive: a static musl build, which runs without glibc.
const LINUX_TARGET: &str = "x86_64-unknown-linux-musl";

/// The target triple of the release archive, the same names as `install.sh`.
const TARGET: &str = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    "aarch64-apple-darwin"
} else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
    "x86_64-apple-darwin"
} else if cfg!(windows) {
    "x86_64-pc-windows-msvc"
} else {
    LINUX_TARGET
};

/// The archive of the release: a zip on Windows, a gzipped tar elsewhere. Both open with `tar`,
/// which Windows 10 and later ship.
const ARCHIVE: &str = if cfg!(windows) { "zip" } else { "tar.gz" };

/// A release that replaced the binary of this process, and the path of that binary. The path is
/// kept because on Linux `current_exe` names the old, deleted inode after the swap.
#[derive(Debug, Clone)]
pub(crate) struct Installed {
    version: String,
    exe: PathBuf,
}

/// The version of this binary.
pub fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("the package version is semver")
}

fn base() -> String {
    std::env::var(BASE_ENV).unwrap_or_else(|_| format!("https://github.com/{REPO}"))
}

/// The tag of the latest release.
pub fn latest_tag() -> Result<String, AppError> {
    // GitHub answers /releases/latest with a redirect to /releases/tag/<tag>; this agent stops
    // there. The downloads use an agent that follows redirects: GitHub serves the assets from a CDN.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .build()
        .into();
    let url = format!("{}/releases/latest", base());
    let response = agent
        .get(&url)
        .call()
        .map_err(|e| AppError::new(format!("cannot find the latest release of {REPO}: {e}")))?;
    let location = response
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| AppError::new(format!("{REPO} has no release yet")))?;
    tag_from_location(location)
}

/// The tag of the latest release when it is newer than this binary.
pub fn newer_tag() -> Result<Option<String>, AppError> {
    let tag = latest_tag()?;
    Ok((tag_version(&tag)? > current_version()).then_some(tag))
}

/// The tag at the end of `https://github.com/<repo>/releases/tag/<tag>`.
fn tag_from_location(location: &str) -> Result<String, AppError> {
    let (_, tag) = location
        .rsplit_once("/releases/tag/")
        .ok_or_else(|| AppError::new(format!("{REPO} has no release yet")))?;
    tag_version(tag)?;
    Ok(tag.to_owned())
}

pub fn tag_version(tag: &str) -> Result<Version, AppError> {
    let version = tag
        .strip_prefix('v')
        .ok_or_else(|| AppError::new(format!("the release tag {tag} does not start with v")))?;
    Version::parse(version)
        .map_err(|e| AppError::new(format!("the release tag {tag} is not a version: {e}")))
}

/// Downloads the CLI of release `tag`, checks its SHA-256 sum, and replaces the binary of this
/// process with it. Returns the path of that binary.
pub fn install(tag: &str) -> Result<PathBuf, AppError> {
    let work = std::env::temp_dir().join(format!("dclean-update-{}", process::id()));
    // Private and new: another user must not swap the archive between the check and the extraction.
    // `create` fails on an existing path, a planted symlink included. On Windows the temporary
    // folder is in the profile of the user, which keeps others out.
    #[cfg_attr(windows, allow(unused_mut, reason = "only Unix sets a mode"))]
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o700);
    builder
        .create(&work)
        .map_err(|e| AppError::new(format!("cannot create {}: {e}", work.display())))?;
    let result = download_and_replace(tag, &work);
    if let Err(e) = fs::remove_dir_all(&work) {
        eprintln!("dclean: cannot remove {}: {e}", work.display());
    }
    result
}

fn download_and_replace(tag: &str, work: &Path) -> Result<PathBuf, AppError> {
    let agent = ureq::Agent::new_with_defaults();
    let name = format!("dclean-{tag}-{TARGET}");
    let url = format!("{}/releases/download/{tag}/{name}.{ARCHIVE}", base());
    let archive = work.join(format!("{name}.{ARCHIVE}"));
    let download = |url: &str| {
        agent
            .get(url)
            .call()
            .map_err(|e| AppError::new(format!("cannot download {url}: {e}")))
    };
    let mut body = download(&url)?.into_body().into_reader();
    io::copy(&mut body, &mut fs::File::create(&archive)?)?;
    let sums = download(&format!("{url}.sha256"))?
        .body_mut()
        .read_to_string()?;
    verify_sha256(&archive, &sums)?;

    let status = process::Command::new("tar")
        .arg("-xf")
        .arg(&archive)
        .arg("-C")
        .arg(work)
        .status()
        .map_err(|e| AppError::new(format!("cannot run tar: {e}")))?;
    if !status.success() {
        return Err(AppError::new(format!(
            "tar cannot extract {}",
            archive.display()
        )));
    }
    let exe = dunce::canonicalize(std::env::current_exe()?)?;
    let binary = format!("dclean{}", std::env::consts::EXE_SUFFIX);
    replace_file(&work.join(&name).join(binary), &exe)?;
    Ok(exe)
}

/// Checks the file against the first word of a `sha256sum` line.
fn verify_sha256(file: &Path, sums: &str) -> Result<(), AppError> {
    let expected = sums
        .split_whitespace()
        .next()
        .ok_or_else(|| AppError::new("the .sha256 file is empty"))?;
    let actual = sha256_hex(&fs::read(file)?);
    if !actual.eq_ignore_ascii_case(expected) {
        return Err(AppError::new(format!(
            "the SHA-256 sum of {} does not match: {actual}, expected {expected}",
            file.display()
        )));
    }
    Ok(())
}

fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Copies `new` next to `target`, then renames it over `target`: the rename is atomic, and a
/// running binary keeps its old inode. Windows cannot replace a running binary, but it can
/// rename it: the old binary moves to `<target>.old` first, and the next update removes it.
fn replace_file(new: &Path, target: &Path) -> Result<(), AppError> {
    let dir = target
        .parent()
        .ok_or_else(|| AppError::new(format!("{} has no folder", target.display())))?;
    let staged = dir.join(format!(".dclean-update-{}", process::id()));
    fs::copy(new, &staged)
        .map_err(|e| AppError::new(format!("cannot write in {}: {e}", dir.display())))?;
    let result = make_executable(&staged).and_then(|()| swap(&staged, target));
    if let Err(e) = result {
        let _ = fs::remove_file(&staged);
        return Err(AppError::new(format!(
            "cannot replace {}: {e}",
            target.display()
        )));
    }
    Ok(())
}

#[cfg(unix)]
fn make_executable(path: &Path) -> io::Result<()> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

/// Windows runs any `.exe` file.
#[cfg(windows)]
fn make_executable(_: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn swap(staged: &Path, target: &Path) -> io::Result<()> {
    fs::rename(staged, target)
}

#[cfg(windows)]
fn swap(staged: &Path, target: &Path) -> io::Result<()> {
    let mut old = target.as_os_str().to_owned();
    old.push(".old");
    // The binary of the last update, which ran when that update renamed it.
    match fs::remove_file(&old) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    fs::rename(target, &old)?;
    fs::rename(staged, target).inspect_err(|_| {
        let _ = fs::rename(&old, target);
    })
}

impl App {
    /// When `[update] auto` is on, checks for a newer release on a thread, installs it over the
    /// binary of this process, and sends [`Event::UpdateReady`]. Returns false when it is off.
    /// For `dclean web`. The TUI schedules its own update effect.
    pub fn start_update(&self) -> bool {
        if !self.lock().config.update.auto {
            return false;
        }
        let app = self.clone();
        let spawned = thread::Builder::new()
            .name("dclean-update".into())
            .spawn(move || match app.install_update() {
                Ok(Some(version)) => (app.0.emit)(Event::UpdateReady(version)),
                Ok(None) => {}
                Err(e) => eprintln!("dclean: the automatic update failed: {}", e.message),
            });
        if let Err(e) = spawned {
            eprintln!("dclean: cannot start the automatic update: {e}");
        }
        true
    }

    /// Checks and installs on the caller's worker thread. The installed path survives until restart.
    pub fn install_update(&self) -> Result<Option<String>, AppError> {
        let Some(tag) = newer_tag()? else {
            return Ok(None);
        };
        let version = tag_version(&tag)?.to_string();
        let exe = install(&tag)?;
        *self.0.update.lock().unwrap_or_else(|e| e.into_inner()) = Some(Installed {
            version: version.clone(),
            exe,
        });
        Ok(Some(version))
    }

    /// The version that replaced the binary of this process and waits for a restart.
    pub fn update_ready(&self) -> Option<String> {
        self.installed().map(|i| i.version)
    }

    fn installed(&self) -> Option<Installed> {
        self.0
            .update
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// The binary to start in place of this process. Refuses when no update waits for a restart,
    /// and while a scan or a cleanup job runs: a restart would stop it halfway.
    pub fn ready_to_restart(&self) -> Result<PathBuf, AppError> {
        let installed = self
            .installed()
            .ok_or_else(|| AppError::new("no update waits for a restart"))?;
        if self.lock().scanning {
            return Err(AppError::new("a scan is running: wait for it to end"));
        }
        if self.list_jobs().iter().any(|j| j.state.is_active()) {
            return Err(AppError::new(
                "a cleanup job is running: wait for it to end",
            ));
        }
        Ok(installed.exe)
    }
}

/// Replaces this process with `exe`, with the same arguments and `env` added. Returns only when
/// the exec fails.
#[cfg(unix)]
pub fn restart(exe: &Path, env: &[(&str, &str)]) -> AppError {
    let error = process::Command::new(exe)
        .args(std::env::args_os().skip(1))
        .envs(env.iter().copied())
        .exec();
    AppError::new(format!("cannot restart {}: {error}", exe.display()))
}

/// Runs `exe` with the same arguments and `env` added, then exits with its code: Windows has no
/// exec. Returns only when `exe` cannot start.
#[cfg(windows)]
pub fn restart(exe: &Path, env: &[(&str, &str)]) -> AppError {
    let status = process::Command::new(exe)
        .args(std::env::args_os().skip(1))
        .envs(env.iter().copied())
        .status();
    match status {
        Ok(status) => process::exit(status.code().unwrap_or(1)),
        Err(error) => AppError::new(format!("cannot restart {}: {error}", exe.display())),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use dclean_core::Config;

    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-update-test-{name}-{}", process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn install_sh_uses_the_update_target() {
        let install = include_str!("../../../install.sh");
        assert!(install.contains(&format!("target={LINUX_TARGET} ;;")));
        if !cfg!(windows) {
            assert!(install.contains(&format!("target={TARGET} ;;")));
        }
    }

    #[test]
    fn update_reads_the_tag_of_the_redirect() {
        let tag =
            tag_from_location("https://github.com/d0whc3r/dclean/releases/tag/v1.2.3").unwrap();
        assert_eq!(tag, "v1.2.3");
        assert!(tag_from_location("https://github.com/d0whc3r/dclean/releases").is_err());
        assert!(tag_from_location("https://github.com/x/y/releases/tag/1.2.3").is_err());
        assert!(tag_from_location("https://github.com/x/y/releases/tag/vnext").is_err());
    }

    #[test]
    fn update_only_counts_a_higher_version_as_newer() {
        let current = Version::parse("0.2.0").unwrap();
        assert!(tag_version("v0.10.0").unwrap() > current);
        assert!(tag_version("v0.2.0").unwrap() <= current);
        assert!(tag_version("v0.1.9").unwrap() <= current);
    }

    #[test]
    fn update_refuses_an_archive_with_a_wrong_sum() {
        let dir = temp_dir("sum");
        let file = dir.join("a.tar.gz");
        fs::write(&file, b"dclean").unwrap();
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let real = sha256_hex(b"dclean");
        let wrong = sha256_hex(b"other");
        assert!(verify_sha256(&file, &format!("{real}  a.tar.gz\n")).is_ok());
        assert!(verify_sha256(&file, &format!("{wrong}  a.tar.gz\n")).is_err());
        assert!(verify_sha256(&file, "").is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn update_replaces_the_target_with_an_executable_copy() {
        let dir = temp_dir("replace");
        let (new, target) = (dir.join("new"), dir.join("dclean"));
        fs::write(&new, b"v2").unwrap();
        fs::write(&target, b"v1").unwrap();
        replace_file(&new, &target).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"v2");
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn update_does_not_start_when_auto_is_off() {
        let dir = temp_dir("auto-off");
        let mut config = Config::default();
        config.update.auto = false;
        let app = App::new(config, dir.clone(), Arc::new(|_| {}));
        assert!(!app.start_update());
        assert_eq!(app.update_ready(), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn update_restart_needs_an_installed_update_and_an_idle_app() {
        let dir = temp_dir("restart");
        let app = App::new(Config::default(), dir.clone(), Arc::new(|_| {}));
        let refused = app.ready_to_restart().unwrap_err();
        assert_eq!(refused.message, "no update waits for a restart");
        *app.0.update.lock().unwrap() = Some(Installed {
            version: "9.9.9".into(),
            exe: dir.join("dclean"),
        });
        assert_eq!(app.update_ready().as_deref(), Some("9.9.9"));
        assert_eq!(app.ready_to_restart().unwrap(), dir.join("dclean"));
        app.lock().scanning = true;
        assert!(app.ready_to_restart().is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
