//! Installed apps and their leftovers on macOS, Linux, and Windows, and a dry-run plan to
//! uninstall one.
//!
//! [`list_apps`] reads app bundles (`*.app` with `Info.plist`) and desktop entries (`*.desktop`)
//! in the app folders of [`Roots`], and the uninstall keys of the registry on Windows. [`plan_uninstall`] finds the leftovers of one app in the
//! leftover folders, with a [`Confidence`] for each. [`uninstall`] moves the selected items of a
//! plan to the Trash.

use std::fs;
use std::path::{Path, PathBuf};

use dclean_core::{UnreadableReason, expand_home, scan};
pub use orphans::{OrphanLeftover, OrphanReport, orphan_leftovers};
pub use packages::PackageDbs;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use specta::Type;

mod orphans;
mod packages;
#[cfg(windows)]
mod registry;

/// Where an app comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// A macOS `*.app` bundle.
    Bundle,
    /// A `*.desktop` file of a system package or of the user.
    Desktop,
    Flatpak,
    Snap,
    /// A Homebrew cask: its bundle, or its Caskroom folder when no bundle of it is installed.
    Brew,
    /// A desktop entry of an installed dpkg package (Debian, Ubuntu).
    Deb,
    /// A desktop entry of an installed rpm package (Fedora, openSUSE).
    Rpm,
    /// A desktop entry of an installed pacman package (Arch).
    Pacman,
    /// An `*.AppImage` file that a desktop entry runs.
    AppImage,
    /// A program of the uninstall keys of the Windows registry.
    Registry,
}

/// Who can remove an app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    /// The current user can move it to the Trash.
    User,
    /// It needs an administrator, root, or its package manager.
    Root,
    /// Part of the OS: under `/System` or protected by SIP on macOS. dclean never removes it.
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, Type)]
pub struct InstalledApp {
    /// The bundle id on macOS, the name of the desktop file without `.desktop` on Linux, and
    /// `<view>\<subkey>` of the uninstall key on Windows, such as `HKCU\Spotify`.
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    /// The `*.app` bundle, the `*.desktop` file, or the `InstallLocation` folder of a Windows
    /// program, empty when its uninstall key names none.
    pub path: PathBuf,
    pub source: Source,
    /// The package of its manager: the flatpak id, the snap name, the cask token, or the dpkg,
    /// rpm, or pacman package.
    pub package: Option<String>,
    pub scope: Scope,
}

/// The measured size of an app, by its path.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, Type)]
pub struct AppSize {
    pub path: PathBuf,
    /// The bundle, the flatpak app folder, or the snap files. `None` for a plain desktop entry,
    /// whose files a system package spreads over the system.
    pub app_bytes: Option<u64>,
    /// The high and medium confidence leftovers.
    pub leftover_bytes: u64,
    /// Why the sizes are incomplete: the first folder or entry that cannot be read, a leftover
    /// folder that cannot be listed first. `None` when every entry was read.
    pub partial: Option<PartialReason>,
}

/// A folder or an entry that cannot be read, so a size counts less than the real size.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, Type)]
pub struct PartialReason {
    pub path: PathBuf,
    pub reason: UnreadableReason,
    /// The other entries under the same size that cannot be read.
    pub more: u32,
}

impl std::fmt::Display for PartialReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let reason = self.reason.text();
        write!(f, "cannot read {} ({reason})", self.path.display())?;
        if self.more > 0 {
            write!(f, " and {} more", self.more)?;
        }
        Ok(())
    }
}

/// How sure the match of a leftover is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    /// The name contains no exact key, only the app name with other words.
    Low,
    /// The name is the app name.
    Medium,
    /// The name is the bundle id or the package, or the app itself.
    High,
}

/// One path of a [`Plan`]. `dev` and `ino` identify it at plan time.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, Type)]
pub struct PlanItem {
    pub path: PathBuf,
    /// Allocated size on disk in bytes.
    pub size: u64,
    pub confidence: Confidence,
    /// The current user cannot move it: it needs an administrator prompt or pkexec.
    pub needs_root: bool,
    pub dev: u64,
    pub ino: u64,
    /// Why its size is incomplete. `None` when every entry was read.
    pub partial: Option<PartialReason>,
}

/// The dry run of an uninstall: what [`uninstall`] can move to the Trash.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, Type)]
pub struct Plan {
    pub app: InstalledApp,
    /// The app first, then by confidence and size.
    pub items: Vec<PlanItem>,
    /// The command that removes the app: its package manager, or the uninstaller of a Windows
    /// program. dclean does not run it.
    pub command: Option<String>,
    /// A process of the app runs now.
    pub running: bool,
    /// The leftover folders that cannot be listed, so the plan can miss leftovers in them.
    pub unreadable_dirs: Vec<PartialReason>,
}

/// The result of one selected path of [`uninstall`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, Type)]
pub struct Outcome {
    pub path: PathBuf,
    pub error: Option<String>,
}

/// The folders to search: app folders hold `*.app` bundles and `*.desktop` files, leftover folders
/// hold the data of the apps, one entry per app.
#[derive(Debug, Clone, Default)]
pub struct Roots {
    pub app_dirs: Vec<PathBuf>,
    pub leftover_dirs: Vec<PathBuf>,
    /// The Homebrew `Caskroom` folders.
    pub caskrooms: Vec<PathBuf>,
    pub packages: PackageDbs,
    /// Read the programs of the uninstall keys of the registry.
    #[cfg(windows)]
    pub registry: bool,
}

impl Roots {
    /// The usual folders of this system, from `$HOME` and the XDG variables.
    #[cfg(target_os = "macos")]
    pub fn system() -> Self {
        let lib = expand_home("~/Library");
        Self {
            app_dirs: vec![
                "/Applications".into(),
                expand_home("~/Applications"),
                "/System/Applications".into(),
            ],
            leftover_dirs: [
                "Application Support",
                "Caches",
                "Preferences",
                "Logs",
                "Saved Application State",
                "Containers",
                "Group Containers",
                "HTTPStorages",
                "WebKit",
                "LaunchAgents",
            ]
            .iter()
            .map(|d| lib.join(d))
            .collect(),
            caskrooms: vec![
                "/opt/homebrew/Caskroom".into(),
                "/usr/local/Caskroom".into(),
            ],
            packages: PackageDbs::default(),
        }
    }

    /// The usual folders of this system: the leftovers in the roaming, local, and shared app data,
    /// and the programs of the registry.
    #[cfg(windows)]
    pub fn system() -> Self {
        Self {
            app_dirs: Vec::new(),
            leftover_dirs: ["APPDATA", "LOCALAPPDATA", "PROGRAMDATA"]
                .iter()
                .filter_map(|var| std::env::var_os(var).map(PathBuf::from))
                .filter(|p| p.is_absolute())
                .collect(),
            caskrooms: Vec::new(),
            packages: PackageDbs::default(),
            registry: true,
        }
    }

    /// The usual folders of this system, from `$HOME` and the XDG variables.
    #[cfg(all(unix, not(target_os = "macos")))]
    pub fn system() -> Self {
        let xdg = |var: &str, default: &str| {
            std::env::var_os(var)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| expand_home(default))
        };
        let data = xdg("XDG_DATA_HOME", "~/.local/share");
        Self {
            // The user folders first: a user entry hides a system entry with the same id.
            app_dirs: vec![
                data.join("applications"),
                data.join("flatpak/exports/share/applications"),
                "/usr/local/share/applications".into(),
                "/usr/share/applications".into(),
                "/var/lib/flatpak/exports/share/applications".into(),
                "/var/lib/snapd/desktop/applications".into(),
            ],
            leftover_dirs: vec![
                xdg("XDG_CONFIG_HOME", "~/.config"),
                xdg("XDG_CACHE_HOME", "~/.cache"),
                data,
                xdg("XDG_STATE_HOME", "~/.local/state"),
                expand_home("~/.var/app"),
                expand_home("~/snap"),
            ],
            caskrooms: Vec::new(),
            packages: PackageDbs {
                dpkg: Some(PathBuf::from("/var/lib/dpkg")).filter(|d| d.join("status").is_file()),
                pacman: Some(PathBuf::from("/var/lib/pacman/local")).filter(|d| d.is_dir()),
                rpm: ["/usr/bin/rpm", "/bin/rpm"]
                    .iter()
                    .any(|p| Path::new(p).is_file()),
            },
        }
    }
}

/// The apps in the app folders of `roots`, by name. The first app with an id hides the next ones.
pub fn list_apps(roots: &Roots) -> Vec<InstalledApp> {
    let uid = current_uid();
    let mut apps: Vec<InstalledApp> = Vec::new();
    for dir in &roots.app_dirs {
        for app in apps_in(dir) {
            if !apps.iter().any(|a| a.id == app.id) {
                apps.push(app);
            }
        }
    }
    #[cfg(windows)]
    if roots.registry {
        apps.extend(registry::apps());
    }
    packages::assign_casks(&mut apps, &roots.caskrooms);
    packages::assign_packages(&mut apps, &roots.packages);
    for app in &mut apps {
        app.scope = scope_of(app, uid);
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

impl Roots {
    /// Why `path` holds or is part of an app bundle that [`list_apps`] reads, or `None`. It
    /// refuses an app folder, a folder that holds a bundle, a bundle, and a path inside one. Each
    /// app folder matches as written and canonical, so a path with its symlinks resolved matches
    /// too.
    pub fn bundle_reason(&self, path: &Path) -> Option<&'static str> {
        for dir in &self.app_dirs {
            let forms: Vec<PathBuf> = [Some(dir.clone()), dunce::canonicalize(dir).ok()]
                .into_iter()
                .flatten()
                .collect();
            if forms.iter().any(|f| f == path) {
                return Some("it is an app folder or holds an app bundle");
            }
            for bundle in bundles_in(dir) {
                let Ok(rel) = bundle.strip_prefix(dir) else {
                    continue;
                };
                for bundle in forms.iter().map(|f| f.join(rel)) {
                    if path.starts_with(&bundle) {
                        return Some("it is an app bundle or inside one");
                    }
                    if bundle.starts_with(path) {
                        return Some("it is an app folder or holds an app bundle");
                    }
                }
            }
        }
        None
    }
}

fn is_bundle(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "app")
}

/// The `*.app` folders in the app folder `dir`, and in its subfolders that are not bundles
/// (`/Applications/Utilities`). A symlink is not a bundle.
fn bundles_in(dir: &Path) -> impl Iterator<Item = PathBuf> {
    entries(dir)
        .filter(|(_, m)| m.is_dir())
        .flat_map(|(path, _)| {
            if is_bundle(&path) {
                vec![path]
            } else {
                entries(&path)
                    .filter(|(p, m)| m.is_dir() && is_bundle(p))
                    .map(|(p, _)| p)
                    .collect()
            }
        })
}

/// The app with this id, without case.
pub fn find_app(roots: &Roots, id: &str) -> Option<InstalledApp> {
    list_apps(roots)
        .into_iter()
        .find(|a| a.id.eq_ignore_ascii_case(id))
}

pub(crate) fn entries(dir: &Path) -> impl Iterator<Item = (PathBuf, fs::Metadata)> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter_map(|e| Some((e.path(), e.metadata().ok()?)))
}

/// The apps in one app folder, and in its subfolders that are not bundles (`/Applications/Utilities`).
fn apps_in(dir: &Path) -> Vec<InstalledApp> {
    let bundles = bundles_in(dir).filter_map(|p| read_bundle(&p));
    // A desktop file can be a symlink (flatpak exports): reading it is safe.
    let desktops = entries(dir)
        .filter(|(p, m)| !m.is_dir() && p.extension().is_some_and(|e| e == "desktop"))
        .filter_map(|(p, _)| read_desktop(&p));
    bundles.chain(desktops).collect()
}

#[derive(Deserialize)]
struct InfoPlist {
    #[serde(rename = "CFBundleIdentifier")]
    id: String,
    #[serde(rename = "CFBundleDisplayName")]
    display_name: Option<String>,
    #[serde(rename = "CFBundleName")]
    name: Option<String>,
    #[serde(rename = "CFBundleShortVersionString")]
    version: Option<String>,
}

pub(crate) fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn read_bundle(path: &Path) -> Option<InstalledApp> {
    let info: InfoPlist = plist::from_file(path.join("Contents/Info.plist")).ok()?;
    Some(InstalledApp {
        id: info.id,
        name: info
            .display_name
            .or(info.name)
            .unwrap_or_else(|| stem(path)),
        version: info.version,
        path: path.to_path_buf(),
        source: Source::Bundle,
        package: None,
        scope: Scope::User,
    })
}

/// A desktop entry of type Application that a menu shows.
fn read_desktop(path: &Path) -> Option<InstalledApp> {
    let text = fs::read_to_string(path).ok()?;
    let (mut name, mut app, mut shown, mut exec) = (None, false, true, None);
    let mut in_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| in_entry) else {
            continue;
        };
        match (key.trim(), value.trim()) {
            ("Name", v) => name = Some(v.to_string()),
            ("Type", v) => app = v == "Application",
            ("Exec", v) => exec = Some(v.to_string()),
            ("NoDisplay" | "Hidden", "true") => shown = false,
            _ => {}
        }
    }
    if !app || !shown {
        return None;
    }
    let id = stem(path);
    let text_path = path.to_string_lossy();
    let (source, package) = if text_path.contains("/flatpak/exports/") {
        (Source::Flatpak, Some(id.clone()))
    } else if text_path.contains("/snapd/desktop/") {
        // A snap exports `<snap>_<app>.desktop`.
        let snap = id.split('_').next().unwrap_or(&id).to_string();
        (Source::Snap, Some(snap))
    } else {
        (Source::Desktop, None)
    };
    let appimage = exec.as_deref().and_then(appimage_of);
    let (source, path) = match appimage {
        Some(file) => (Source::AppImage, file),
        None => (source, path.to_path_buf()),
    };
    Some(InstalledApp {
        name: name.unwrap_or_else(|| id.clone()),
        id,
        version: None,
        path,
        source,
        package,
        scope: Scope::User,
    })
}

/// The `*.AppImage` file that the `Exec` line of a desktop entry runs, when it exists.
fn appimage_of(exec: &str) -> Option<PathBuf> {
    let program = exec.split_whitespace().next()?.trim_matches(['"', '\'']);
    let path = PathBuf::from(program);
    let is_appimage = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("appimage"));
    (is_appimage && path.is_absolute() && path.is_file()).then_some(path)
}

/// SIP protects a file with this flag (`SF_RESTRICTED`).
#[cfg(target_os = "macos")]
const SF_RESTRICTED: u32 = 0x0008_0000;

#[cfg(target_os = "macos")]
fn sip_protected(meta: &fs::Metadata) -> bool {
    use std::os::macos::fs::MetadataExt as _;
    meta.st_flags() & SF_RESTRICTED != 0
}

#[cfg(not(target_os = "macos"))]
fn sip_protected(_: &fs::Metadata) -> bool {
    false
}

/// The scope of `app` for the user `uid`.
// ponytail: Linux has no system scope; mark essential packages (dpkg Priority: required) when users ask.
fn scope_of(app: &InstalledApp, uid: u32) -> Scope {
    // The hive of the uninstall key gives the scope: a program of the machine needs an
    // administrator, whatever folder it names.
    if app.source == Source::Registry {
        return app.scope;
    }
    if app.path.starts_with("/System") {
        return Scope::System;
    }
    let Ok(meta) = fs::symlink_metadata(&app.path) else {
        return Scope::Root;
    };
    let system_package = match app.source {
        Source::Snap | Source::Deb | Source::Rpm | Source::Pacman => true,
        Source::Flatpak => app.path.starts_with("/var/lib/flatpak"),
        Source::Bundle | Source::Desktop | Source::Brew | Source::AppImage | Source::Registry => {
            false
        }
    };
    if sip_protected(&meta) {
        Scope::System
    } else if system_package || needs_root(&app.path, &meta, uid) {
        Scope::Root
    } else {
        Scope::User
    }
}

/// Lowercase letters and digits only: "Google Chrome" and "google-chrome" match.
fn squash(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// The confidence that the leftover entry `name` belongs to `app`, or `None`.
// ponytail: plain name rules, no list of known paths per app; add per-app overrides when users report misses.
fn confidence(name: &str, app: &InstalledApp) -> Option<Confidence> {
    let mut entry = name.to_lowercase();
    for ext in [".plist", ".savedstate"] {
        if let Some(s) = entry.strip_suffix(ext) {
            entry = s.to_string();
        }
    }
    let high = Some(&app.id)
        .filter(|id| id.contains('.'))
        .into_iter()
        .chain(&app.package)
        .map(|k| k.to_lowercase());
    for key in high {
        // `com.app.helper`, or `TEAMID.com.app` in Group Containers.
        if entry == key
            || entry.starts_with(&format!("{key}."))
            || entry.ends_with(&format!(".{key}"))
        {
            return Some(Confidence::High);
        }
    }
    let entry = squash(&entry);
    let names = [squash(&app.name), squash(&stem(&app.path))];
    if names.iter().any(|n| !n.is_empty() && *n == entry) {
        return Some(Confidence::Medium);
    }
    // Four letters at least, so short names do not match half the folder.
    names
        .iter()
        .any(|n| n.len() >= 4 && entry.contains(n.as_str()))
        .then_some(Confidence::Low)
}

/// The uid of the current user: the owner of `$HOME`, or `u32::MAX` (nobody) without one.
// ponytail: the owner of $HOME, not geteuid (unsafe_code is forbidden); use rustix::process::geteuid if dclean runs with the HOME of another user.
#[cfg(unix)]
fn current_uid() -> u32 {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(expand_home("~")).map_or(u32::MAX, |m| m.uid())
}

/// Windows has no uid: [`needs_root`] reads the profile folder of the user instead.
#[cfg(windows)]
fn current_uid() -> u32 {
    0
}

/// The user `uid` cannot move `path`: another user owns it, or its parent is neither the user's
/// nor writable by a group or others.
// ponytail: a group-writable parent counts as writable (admin on /Applications) without a check of the groups of the user.
#[cfg(unix)]
fn needs_root(path: &Path, meta: &fs::Metadata, uid: u32) -> bool {
    use std::os::unix::fs::MetadataExt;
    let parent_ok = path
        .parent()
        .and_then(|p| fs::symlink_metadata(p).ok())
        .is_some_and(|p| p.uid() == uid || p.mode() & 0o022 != 0);
    meta.uid() != uid || !parent_ok
}

/// A path outside the profile folder of the user needs an administrator, such as a folder in
/// `Program Files` or `ProgramData`.
// ponytail: the profile folder, not the ACL of the path; read the ACL if users report wrong scopes.
#[cfg(windows)]
fn needs_root(path: &Path, _: &fs::Metadata, _: u32) -> bool {
    !path.starts_with(expand_home("~"))
}

/// The size of `path`, and why it is incomplete: the entries that cannot be read.
fn size_of(path: &Path, meta: &fs::Metadata) -> (u64, Option<PartialReason>) {
    if !meta.is_dir() {
        return (dclean_core::fsmeta::disk_bytes(meta), None);
    }
    match scan(path) {
        Ok(tree) => {
            let partial = tree.unreadable.first().map(|u| PartialReason {
                path: PathBuf::from(&u.path),
                reason: u.reason,
                more: u32::try_from(tree.errors.saturating_sub(1)).unwrap_or(u32::MAX),
            });
            (tree.nodes[0].size, partial)
        }
        Err(e) => (0, Some(unread(path, &e))),
    }
}

fn unread(path: &Path, error: &std::io::Error) -> PartialReason {
    PartialReason {
        path: path.to_path_buf(),
        reason: UnreadableReason::of(error),
        more: 0,
    }
}

/// The dry run of the uninstall of `app`: the app and its leftovers in the leftover folders of
/// `roots`, with their size. A symlink is never proposed.
pub fn plan_uninstall(app: &InstalledApp, roots: &Roots) -> Plan {
    Plan {
        running: is_running(app, &processes()),
        ..build_plan(app, roots)
    }
}

/// The plan of `app`, without the check of its processes.
fn build_plan(app: &InstalledApp, roots: &Roots) -> Plan {
    let uid = current_uid();
    let item = |path: PathBuf, meta: &fs::Metadata, confidence| {
        let (size, partial) = size_of(&path, meta);
        // (0, 0) matches no entry, so an item without an identity is refused at removal.
        let (dev, ino) = dclean_core::fsmeta::identity(&path, meta).unwrap_or_default();
        PlanItem {
            size,
            needs_root: needs_root(&path, meta, uid),
            dev,
            ino,
            confidence,
            path,
            partial,
        }
    };
    let mut unreadable_dirs = Vec::new();
    let mut items = Vec::new();
    // A packaged app leaves through its package manager, which also removes its files.
    let command = packages::remove_command(app);
    if command.is_none()
        && let Ok(meta) = fs::symlink_metadata(&app.path)
        && !meta.is_symlink()
    {
        items.push(item(app.path.clone(), &meta, Confidence::High));
    }
    let mut leftovers: Vec<PlanItem> = roots
        .leftover_dirs
        .iter()
        .flat_map(|dir| match fs::read_dir(dir) {
            Ok(entries) => Some(entries),
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    unreadable_dirs.push(unread(dir, &e));
                }
                None
            }
        })
        .flatten()
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let confidence = confidence(&e.file_name().to_string_lossy(), app)?;
            let meta = fs::symlink_metadata(e.path()).ok()?;
            (!meta.is_symlink() && e.path() != app.path).then(|| item(e.path(), &meta, confidence))
        })
        .collect();
    leftovers.sort_by_key(|i| (std::cmp::Reverse(i.confidence), std::cmp::Reverse(i.size)));
    items.extend(leftovers);
    Plan {
        app: app.clone(),
        items,
        command,
        running: false,
        unreadable_dirs,
    }
}

/// The program paths of the processes that run now, or none when PowerShell fails.
#[cfg(windows)]
fn processes() -> Vec<String> {
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-Process | ForEach-Object Path",
        ])
        .output();
    match out {
        Ok(out) => String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_string)
            .collect(),
        Err(e) => {
            eprintln!("dclean: cannot list the processes with PowerShell: {e}");
            Vec::new()
        }
    }
}

/// The command lines of the processes that run now, or none when `ps` fails.
#[cfg(unix)]
fn processes() -> Vec<String> {
    match std::process::Command::new("ps")
        .args(["-A", "-o", "args="])
        .output()
    {
        Ok(out) => String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_string)
            .collect(),
        Err(e) => {
            eprintln!("dclean: cannot list the processes with ps: {e}");
            Vec::new()
        }
    }
}

/// A command line of `processes` belongs to `app`: it runs a file of the bundle, it names the
/// flatpak or the snap, or its program has the name of the desktop entry.
// ponytail: a desktop entry matches by the name of its file, not by its Exec line; read Exec when it misses apps.
fn is_running(app: &InstalledApp, processes: &[String]) -> bool {
    let bundle = format!("{}/", app.path.display());
    let entry = stem(&app.path);
    processes.iter().any(|line| match app.source {
        Source::Bundle | Source::Brew => line.starts_with(&bundle),
        Source::AppImage => line
            .split_whitespace()
            .next()
            .is_some_and(|program| Path::new(program) == app.path),
        Source::Flatpak | Source::Snap => app
            .package
            .as_ref()
            .is_some_and(|p| line.split_whitespace().any(|w| w.contains(p.as_str()))),
        Source::Desktop | Source::Deb | Source::Rpm | Source::Pacman => line
            .split_whitespace()
            .next()
            .and_then(|program| Path::new(program).file_name())
            .is_some_and(|name| name.to_string_lossy() == entry),
        // A program of the install folder: Windows paths compare without case.
        Source::Registry => {
            !app.path.as_os_str().is_empty()
                && line
                    .to_lowercase()
                    .starts_with(&app.path.to_string_lossy().to_lowercase())
        }
    })
}

/// The files of a flatpak or a snap package: the app folder of the flatpak installation that
/// exports the desktop file, or the `.snap` files of the snap.
fn package_paths(app: &InstalledApp) -> Vec<PathBuf> {
    let Some(package) = &app.package else {
        return Vec::new();
    };
    match app.source {
        Source::Flatpak => {
            let text = app.path.to_string_lossy();
            text.find("/exports/")
                .map(|at| vec![Path::new(&text[..at]).join("app").join(package)])
                .unwrap_or_default()
        }
        Source::Snap => entries(Path::new("/var/lib/snapd/snaps"))
            .map(|(p, _)| p)
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with(&format!("{package}_")))
            })
            .collect(),
        Source::Bundle
        | Source::Desktop
        | Source::Brew
        | Source::Deb
        | Source::Rpm
        | Source::Pacman
        | Source::AppImage
        | Source::Registry => Vec::new(),
    }
}

/// The size of `app` and of its high and medium confidence leftovers.
fn measure(app: &InstalledApp, roots: &Roots) -> AppSize {
    let plan = build_plan(app, roots);
    let mut partial = plan.unreadable_dirs.first().cloned().or_else(|| {
        plan.items
            .iter()
            .filter(|i| i.confidence >= Confidence::Medium)
            .find_map(|i| i.partial.clone())
    });
    let mut sized = |path: &Path, meta: &fs::Metadata| {
        let (size, unread) = size_of(path, meta);
        partial = partial.take().or(unread);
        size
    };
    let app_bytes = match app.source {
        Source::Bundle | Source::AppImage => plan
            .items
            .iter()
            .find(|i| i.path == app.path)
            .map(|i| i.size),
        // The manager or the uninstaller removes the bundle, the Caskroom folder, or the install
        // folder, so the plan holds no item.
        Source::Brew | Source::Registry => fs::symlink_metadata(&app.path)
            .ok()
            .map(|meta| sized(&app.path, &meta)),
        Source::Desktop | Source::Deb | Source::Rpm | Source::Pacman => None,
        Source::Flatpak | Source::Snap => Some(
            package_paths(app)
                .iter()
                .filter_map(|p| Some(sized(p, &fs::symlink_metadata(p).ok()?)))
                .sum(),
        ),
    };
    let leftover_bytes = plan
        .items
        .iter()
        .filter(|i| i.path != app.path && i.confidence >= Confidence::Medium)
        .map(|i| i.size)
        .sum();
    AppSize {
        path: app.path.clone(),
        app_bytes,
        leftover_bytes,
        partial,
    }
}

/// The sizes of `apps`, measured in parallel, in the order of `apps`. `on_measured` sees each size
/// as soon as it is measured, from the thread that measured it. Once `should_stop` is true, the
/// apps not started yet are skipped and left out.
pub fn measure_apps(
    apps: &[InstalledApp],
    roots: &Roots,
    on_measured: &(dyn Fn(&AppSize) + Sync),
    should_stop: &(dyn Fn() -> bool + Sync),
) -> Vec<AppSize> {
    apps.par_iter()
        .filter_map(|app| {
            if should_stop() {
                return None;
            }
            let size = measure(app, roots);
            on_measured(&size);
            Some(size)
        })
        .collect()
}

/// Moves the `selection` of `plan` to the Trash. Refuses a path that is not in the plan, an item
/// that needs root, and an item replaced since the plan. Never follows symlinks.
pub fn uninstall(plan: &Plan, selection: &[PathBuf]) -> Vec<Outcome> {
    selection
        .iter()
        .map(|path| Outcome {
            path: path.clone(),
            error: trash_item(plan, path).err(),
        })
        .collect()
}

fn trash_item(plan: &Plan, path: &Path) -> Result<(), String> {
    if plan.app.scope == Scope::System {
        return Err(
            "protected: a system app is part of the OS, and dclean never removes it".into(),
        );
    }
    let item = plan
        .items
        .iter()
        .find(|i| i.path == path)
        .ok_or("not in the plan")?;
    if item.needs_root {
        // ponytail: root items are only planned; run them through pkexec (Linux) or an administrator prompt (macOS) when the jobs of epic #11-A land.
        return Err("needs root: dclean does not run root actions yet, remove it by hand".into());
    }
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    let same =
        dclean_core::fsmeta::identity(path, &meta).is_ok_and(|id| id == (item.dev, item.ino));
    if meta.is_symlink() || !same {
        return Err("changed since the plan; plan again before removing it".into());
    }
    dclean_core::move_to_trash(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh temporary folder for one test.
    pub(crate) fn fixture(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-apps-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub(crate) fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    const INFO: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>com.example.Fake</string>
<key>CFBundleName</key><string>Fake App</string>
<key>CFBundleShortVersionString</key><string>1.2.3</string>
</dict></plist>"#;

    fn fake_bundle(apps: &Path) -> PathBuf {
        let bundle = apps.join("Fake App.app");
        write(&bundle.join("Contents/Info.plist"), INFO);
        write(&bundle.join("Contents/MacOS/fake"), &"x".repeat(8192));
        bundle
    }

    #[cfg(unix)]
    #[test]
    fn detects_bundle_from_info_plist() {
        let dir = fixture("bundle");
        let bundle = fake_bundle(&dir.join("Applications"));
        write(
            &dir.join("Applications/Utilities/Tool.app/Contents/Info.plist"),
            &INFO
                .replace("com.example.Fake", "com.example.Tool")
                .replace("Fake App", "Tool"),
        );
        write(
            &dir.join("Applications/Broken.app/Contents/Info.plist"),
            "not a plist",
        );
        std::os::unix::fs::symlink(&bundle, dir.join("Applications/Link.app")).unwrap();
        let roots = Roots {
            app_dirs: vec![dir.join("Applications")],
            ..Roots::default()
        };

        let apps = list_apps(&roots);
        fs::remove_dir_all(&dir).unwrap();

        let summary: Vec<_> = apps
            .iter()
            .map(|a| {
                (
                    a.id.as_str(),
                    a.name.as_str(),
                    a.version.as_deref(),
                    a.source,
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                (
                    "com.example.Fake",
                    "Fake App",
                    Some("1.2.3"),
                    Source::Bundle
                ),
                ("com.example.Tool", "Tool", Some("1.2.3"), Source::Bundle),
            ]
        );
        assert_eq!(apps[0].path, bundle);
    }

    #[test]
    fn detects_desktop_entries_and_packages() {
        let dir = fixture("desktop");
        let entry = |name: &str, extra: &str| {
            format!(
                "[Desktop Entry]\nType=Application\nName={name}\n{extra}\n[Desktop Action new]\nName=New Window\n"
            )
        };
        let user = dir.join("share/applications");
        write(
            &user.join("code.desktop"),
            &entry("Visual Studio Code", "Exec=code"),
        );
        write(
            &user.join("hidden.desktop"),
            &entry("Hidden", "NoDisplay=true"),
        );
        write(
            &user.join("link.desktop"),
            "[Desktop Entry]\nType=Link\nName=Web\n",
        );
        let flatpak = dir.join("flatpak/exports/share/applications");
        write(&flatpak.join("org.gnome.Maps.desktop"), &entry("Maps", ""));
        let snap = dir.join("snapd/desktop/applications");
        write(&snap.join("firefox_firefox.desktop"), &entry("Firefox", ""));
        let roots = Roots {
            app_dirs: vec![user, flatpak, snap],
            ..Roots::default()
        };

        let apps = list_apps(&roots);
        fs::remove_dir_all(&dir).unwrap();

        let summary: Vec<_> = apps
            .iter()
            .map(|a| {
                (
                    a.id.as_str(),
                    a.name.as_str(),
                    a.source,
                    a.package.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                ("firefox_firefox", "Firefox", Source::Snap, Some("firefox")),
                (
                    "org.gnome.Maps",
                    "Maps",
                    Source::Flatpak,
                    Some("org.gnome.Maps")
                ),
                ("code", "Visual Studio Code", Source::Desktop, None),
            ]
        );
    }

    #[test]
    fn plan_rates_leftovers_by_confidence() {
        let dir = fixture("plan");
        let bundle = fake_bundle(&dir.join("Applications"));
        let lib = dir.join("Library");
        write(&lib.join("Preferences/com.example.Fake.plist"), "p");
        write(
            &lib.join("Caches/com.example.Fake/cache.db"),
            &"c".repeat(16384),
        );
        write(&lib.join("Group Containers/TEAM.com.example.Fake/g"), "g");
        write(&lib.join("Application Support/Fake App/data"), "d");
        write(&lib.join("Logs/FakeAppHelper/log"), "l");
        write(&lib.join("Application Support/Other/data"), "o");
        write(&lib.join("Caches/com.example.Fakeroo/x"), "x");
        let roots = Roots {
            app_dirs: vec![dir.join("Applications")],
            leftover_dirs: [
                "Preferences",
                "Caches",
                "Group Containers",
                "Application Support",
                "Logs",
            ]
            .iter()
            .map(|d| lib.join(d))
            .collect(),
            ..Roots::default()
        };

        let app = find_app(&roots, "COM.EXAMPLE.FAKE").unwrap();
        let plan = plan_uninstall(&app, &roots);
        fs::remove_dir_all(&dir).unwrap();

        assert!(
            plan.items
                .is_sorted_by_key(|i| std::cmp::Reverse(i.confidence))
        );
        let mut rated: Vec<_> = plan
            .items
            .iter()
            .map(|i| {
                (
                    i.path.strip_prefix(&dir).unwrap().to_str().unwrap(),
                    i.confidence,
                )
            })
            .collect();
        rated.sort_by_key(|(path, c)| (std::cmp::Reverse(*c), *path));
        assert_eq!(
            rated,
            [
                ("Applications/Fake App.app", Confidence::High),
                ("Library/Caches/com.example.Fake", Confidence::High),
                (
                    "Library/Group Containers/TEAM.com.example.Fake",
                    Confidence::High
                ),
                (
                    "Library/Preferences/com.example.Fake.plist",
                    Confidence::High
                ),
                ("Library/Application Support/Fake App", Confidence::Medium),
                ("Library/Logs/FakeAppHelper", Confidence::Low),
            ]
        );
        assert_eq!(plan.items[0].path, bundle);
        assert!(plan.items[0].size >= 8192, "the bundle is measured");
        assert!(plan.items[1].size >= 16384, "a leftover folder is measured");
        assert!(plan.items.iter().all(|i| !i.needs_root));
        assert_eq!(plan.command, None);
    }

    #[cfg(unix)]
    #[test]
    fn plan_skips_symlinks_and_marks_root() {
        let dir = fixture("symlink");
        let bundle = fake_bundle(&dir.join("Applications"));
        let outside = dir.join("outside");
        write(&outside.join("secret"), "s");
        let caches = dir.join("Caches");
        fs::create_dir_all(&caches).unwrap();
        std::os::unix::fs::symlink(&outside, caches.join("com.example.Fake")).unwrap();
        let roots = Roots {
            app_dirs: vec![dir.join("Applications")],
            leftover_dirs: vec![caches],
            ..Roots::default()
        };

        let plan = plan_uninstall(&find_app(&roots, "com.example.Fake").unwrap(), &roots);
        fs::remove_dir_all(&dir).unwrap();

        let paths: Vec<_> = plan.items.iter().map(|i| &i.path).collect();
        assert_eq!(paths, [&bundle], "the symlinked leftover is not proposed");
        let usr = Path::new("/usr");
        let meta = fs::symlink_metadata(usr).unwrap();
        assert!(needs_root(usr, &meta, current_uid()), "root owns /usr");
    }

    #[test]
    fn scope_marks_system_root_and_user_apps() {
        let dir = fixture("scope");
        let bundle = fake_bundle(&dir.join("Applications"));
        let roots = Roots {
            app_dirs: vec![dir.join("Applications")],
            ..Roots::default()
        };
        let mut app = list_apps(&roots).remove(0);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(app.scope, Scope::User, "the user owns {}", bundle.display());
        let uid = current_uid();
        app.path = "/System/Applications/Calculator.app".into();
        assert_eq!(scope_of(&app, uid), Scope::System);
        // Root owns both; SIP protects /usr on macOS, not /Applications.
        let root_owned = if cfg!(target_os = "macos") {
            "/Applications"
        } else {
            "/usr"
        };
        app.path = root_owned.into();
        assert_eq!(scope_of(&app, uid), Scope::Root, "root owns {root_owned}");
    }

    #[test]
    fn uninstall_refuses_a_system_app() {
        let dir = fixture("system");
        let bundle = fake_bundle(&dir.join("Applications"));
        let roots = Roots {
            app_dirs: vec![dir.join("Applications")],
            ..Roots::default()
        };
        let mut plan = plan_uninstall(&find_app(&roots, "com.example.Fake").unwrap(), &roots);
        plan.app.scope = Scope::System;

        let outcome = uninstall(&plan, std::slice::from_ref(&bundle)).remove(0);
        let kept = bundle.exists();
        fs::remove_dir_all(&dir).unwrap();

        assert!(outcome.error.unwrap().starts_with("protected"));
        assert!(kept);
    }

    #[cfg(unix)]
    #[test]
    fn size_counts_the_app_and_its_leftovers_without_symlinks() {
        let dir = fixture("size");
        fake_bundle(&dir.join("Applications"));
        let caches = dir.join("Caches");
        write(&caches.join("com.example.Fake/data"), &"c".repeat(16384));
        write(&caches.join("FakeAppHelper/log"), &"l".repeat(65536));
        let outside = dir.join("outside");
        write(&outside.join("big"), &"s".repeat(1 << 20));
        let prefs = dir.join("Preferences");
        fs::create_dir_all(&prefs).unwrap();
        std::os::unix::fs::symlink(&outside, prefs.join("com.example.Fake")).unwrap();
        let roots = Roots {
            app_dirs: vec![dir.join("Applications")],
            leftover_dirs: vec![caches, prefs],
            ..Roots::default()
        };

        let sizes = measure_apps(&list_apps(&roots), &roots, &|_| {}, &|| false);
        fs::remove_dir_all(&dir).unwrap();

        let size = &sizes[0];
        assert!(size.app_bytes.unwrap() >= 8192, "the bundle is measured");
        assert!(
            (16384..65536).contains(&size.leftover_bytes),
            "only the high leftover counts, not the low one or the symlink: {}",
            size.leftover_bytes
        );
    }

    #[test]
    fn running_matches_bundle_package_and_desktop_entry() {
        let app = |path: &str, source, package: Option<&str>| InstalledApp {
            id: "id".into(),
            name: "Name".into(),
            version: None,
            path: path.into(),
            source,
            package: package.map(Into::into),
            scope: Scope::User,
        };
        let ps = [
            "/Applications/Fake.app/Contents/MacOS/Fake -psn".to_string(),
            "bwrap --args 41 org.gnome.Maps".to_string(),
            "/usr/bin/code --type=renderer".to_string(),
        ];

        assert!(is_running(
            &app("/Applications/Fake.app", Source::Bundle, None),
            &ps
        ));
        assert!(!is_running(
            &app("/Applications/Fak.app", Source::Bundle, None),
            &ps
        ));
        let maps = app(
            "/x/org.gnome.Maps.desktop",
            Source::Flatpak,
            Some("org.gnome.Maps"),
        );
        assert!(is_running(&maps, &ps));
        assert!(is_running(
            &app(
                "/usr/share/applications/code.desktop",
                Source::Desktop,
                None
            ),
            &ps
        ));
        assert!(!is_running(
            &app("/usr/share/applications/vim.desktop", Source::Desktop, None),
            &ps
        ));
    }

    #[test]
    fn uninstall_refuses_root_unknown_and_changed() {
        let dir = fixture("refuse");
        let bundle = fake_bundle(&dir.join("Applications"));
        let roots = Roots {
            app_dirs: vec![dir.join("Applications")],
            ..Roots::default()
        };
        let mut plan = plan_uninstall(&find_app(&roots, "com.example.Fake").unwrap(), &roots);
        let mut root = plan.items[0].clone();
        root.needs_root = true;
        root.path = dir.join("root-item");
        let mut changed = plan.items[0].clone();
        changed.ino += 1;
        changed.path = dir.join("changed-item");
        fs::create_dir(&changed.path).unwrap();
        plan.items.extend([root.clone(), changed.clone()]);

        let outcomes = uninstall(&plan, &[root.path, changed.path, dir.join("unknown")]);
        let bundle_kept = bundle.exists();
        let changed_kept = dir.join("changed-item").exists();
        fs::remove_dir_all(&dir).unwrap();

        let errors: Vec<_> = outcomes
            .iter()
            .map(|o| o.error.as_deref().unwrap())
            .collect();
        assert!(errors[0].starts_with("needs root"), "{}", errors[0]);
        assert!(
            errors[1].starts_with("changed since the plan"),
            "{}",
            errors[1]
        );
        assert_eq!(errors[2], "not in the plan");
        assert!(bundle_kept && changed_kept);
    }

    #[test]
    fn owner_appimage_from_the_exec_line_of_a_desktop_entry() {
        let dir = fixture("appimage");
        let image = dir.join("bin/Tool-1.0-x86_64.AppImage");
        write(&image, &"x".repeat(8192));
        let apps_dir = dir.join("applications");
        write(
            &apps_dir.join("tool.desktop"),
            &format!(
                "[Desktop Entry]\nType=Application\nName=Tool\nExec=\"{}\" %U\n",
                image.display()
            ),
        );
        write(
            &apps_dir.join("missing.desktop"),
            "[Desktop Entry]\nType=Application\nName=Missing\nExec=/no/such/Missing.AppImage\n",
        );
        let roots = Roots {
            app_dirs: vec![apps_dir],
            ..Roots::default()
        };

        let apps = list_apps(&roots);
        let plan = build_plan(&apps[1], &roots);
        let size = measure(&apps[1], &roots);
        fs::remove_dir_all(&dir).unwrap();

        let found: Vec<_> = apps.iter().map(|a| (a.name.as_str(), a.source)).collect();
        assert_eq!(
            found,
            [("Missing", Source::Desktop), ("Tool", Source::AppImage)]
        );
        assert_eq!(apps[1].path, image);
        assert_eq!(plan.command, None);
        assert_eq!(plan.items[0].path, image);
        assert!(size.app_bytes.is_some_and(|b| b >= 8192));
    }

    #[test]
    fn package_plan_of_a_cask_shows_brew_and_keeps_the_leftovers() {
        let dir = fixture("cask-plan");
        let bundle = fake_bundle(&dir.join("Applications"));
        let room = dir.join("Caskroom");
        fs::create_dir_all(room.join("fake/1.2.3")).unwrap();
        write(
            &room.join("fake/.metadata/1.2.3/20261201000000.000/Casks/fake.json"),
            r#"{"artifacts":[{"app":["Fake App.app"]}]}"#,
        );
        let prefs = dir.join("Preferences");
        write(&prefs.join("com.example.Fake.plist"), "x");
        let roots = Roots {
            app_dirs: vec![dir.join("Applications")],
            leftover_dirs: vec![prefs.clone()],
            caskrooms: vec![room],
            ..Roots::default()
        };

        let apps = list_apps(&roots);
        let plan = build_plan(&apps[0], &roots);
        let size = measure(&apps[0], &roots);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            (apps[0].source, apps[0].path.clone()),
            (Source::Brew, bundle.clone())
        );
        assert_eq!(plan.command.as_deref(), Some("brew uninstall --cask fake"));
        assert!(
            plan.items.iter().all(|i| i.path != bundle),
            "the app is brew's to remove"
        );
        assert_eq!(
            plan.items
                .iter()
                .map(|i| (i.path.clone(), i.confidence))
                .collect::<Vec<_>>(),
            [(prefs.join("com.example.Fake.plist"), Confidence::High)]
        );
        assert!(size.app_bytes.is_some_and(|b| b >= 8192));
    }

    #[test]
    fn package_plan_of_a_linux_package_shows_its_manager_command() {
        let app = |source, package: &str| InstalledApp {
            id: "editor".into(),
            name: "Editor".into(),
            version: Some("1.0".into()),
            path: "/usr/share/applications/editor.desktop".into(),
            source,
            package: Some(package.into()),
            scope: Scope::Root,
        };
        let roots = Roots::default();
        let commands: Vec<_> = [
            (Source::Deb, "gedit"),
            (Source::Pacman, "kate"),
            (Source::Rpm, "firefox"),
        ]
        .into_iter()
        .map(|(source, package)| build_plan(&app(source, package), &roots))
        .map(|plan| (plan.command, plan.items.len()))
        .collect();

        assert_eq!(
            commands,
            [
                (Some("sudo apt remove gedit".to_string()), 0),
                (Some("sudo pacman -R kate".to_string()), 0),
                (Some("sudo dnf remove firefox".to_string()), 0),
            ]
        );
    }
}
