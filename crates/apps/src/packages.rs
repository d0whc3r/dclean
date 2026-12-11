//! The package managers that own apps: Homebrew casks on macOS, and dpkg, pacman, and rpm on
//! Linux. dclean reads their databases without root and never runs a manager to change anything.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::{InstalledApp, Scope, Source};

/// The package and the version that own a file.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Owner {
    package: String,
    version: String,
}

/// One installed Homebrew cask.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Cask {
    token: String,
    version: Option<String>,
    /// The file names of its `app` artifacts, such as `Firefox.app`.
    apps: Vec<String>,
    dir: PathBuf,
}

/// Marks the bundles that a cask of `caskrooms` installed as `brew`, and lists each other cask at
/// its Caskroom folder. A bundle that no cask names keeps its source.
pub(crate) fn assign_casks(apps: &mut Vec<InstalledApp>, caskrooms: &[PathBuf]) {
    for cask in caskrooms.iter().flat_map(|room| casks_in(room)) {
        let bundle = apps.iter_mut().find(|a| {
            a.source == Source::Bundle
                && a.path
                    .file_name()
                    .is_some_and(|n| cask.apps.iter().any(|c| **c == *n))
        });
        match bundle {
            Some(app) => {
                app.source = Source::Brew;
                app.version = cask.version.or(app.version.take());
                app.package = Some(cask.token);
            }
            None => apps.push(InstalledApp {
                id: cask.token.clone(),
                name: cask.token.clone(),
                version: cask.version,
                path: cask.dir,
                source: Source::Brew,
                package: Some(cask.token),
                scope: Scope::User,
            }),
        }
    }
}

fn casks_in(room: &Path) -> Vec<Cask> {
    let mut casks: Vec<Cask> = crate::entries(room)
        .filter(|(_, meta)| meta.is_dir())
        .map(|(dir, _)| read_cask(dir))
        .collect();
    casks.sort_by(|a, b| a.token.cmp(&b.token));
    casks
}

/// A cask from its Caskroom folder: the version folder, and the app artifacts of the newest
/// metadata file. A missing or malformed metadata file gives no apps.
fn read_cask(dir: PathBuf) -> Cask {
    let token = file_name(&dir);
    let version = sorted_dirs(&dir)
        .into_iter()
        .map(|d| file_name(&d))
        .rfind(|name| !name.starts_with('.'));
    let metadata = sorted_dirs(&dir.join(".metadata"))
        .into_iter()
        .flat_map(|v| sorted_dirs(&v))
        .map(|stamp| stamp.join("Casks").join(format!("{token}.json")))
        .rfind(|f| f.is_file());
    let apps = metadata.map(|f| cask_apps(&f)).unwrap_or_default();
    Cask {
        token,
        version,
        apps,
        dir,
    }
}

fn sorted_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = crate::entries(dir)
        .filter(|(_, meta)| meta.is_dir())
        .map(|(p, _)| p)
        .collect();
    dirs.sort();
    dirs
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The file names of the `app` artifacts of a cask JSON file. An artifact is a path, or an
/// object with a `target`, which is skipped.
fn cask_apps(file: &Path) -> Vec<String> {
    let Some(json) = fs::read_to_string(file)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
    else {
        eprintln!("dclean: cannot read the cask metadata {}", file.display());
        return Vec::new();
    };
    json["artifacts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["app"].as_array())
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .map(|s| file_name(Path::new(s)))
        .collect()
}

/// Where the Linux package databases are.
#[derive(Debug, Clone, Default)]
pub struct PackageDbs {
    /// `/var/lib/dpkg`.
    pub dpkg: Option<PathBuf>,
    /// `/var/lib/pacman/local`.
    pub pacman: Option<PathBuf>,
    /// Ask `rpm -qf` for the files that dpkg and pacman do not own.
    pub rpm: bool,
}

/// Gives each desktop entry that an installed package owns the source and the package of its
/// manager. An entry that no package owns keeps the source `desktop`.
pub(crate) fn assign_packages(apps: &mut [InstalledApp], dbs: &PackageDbs) {
    let files: Vec<PathBuf> = apps
        .iter()
        .filter(|a| a.source == Source::Desktop)
        .map(|a| a.path.clone())
        .collect();
    if files.is_empty() {
        return;
    }
    let mut owners: HashMap<PathBuf, (Source, Owner)> = HashMap::new();
    if let Some(dir) = &dbs.dpkg {
        let found = dpkg_owners(dir, &files);
        owners.extend(found.into_iter().map(|(p, o)| (p, (Source::Deb, o))));
    }
    if let Some(dir) = &dbs.pacman {
        let found = pacman_owners(dir, &files);
        owners.extend(found.into_iter().map(|(p, o)| (p, (Source::Pacman, o))));
    }
    let rest: Vec<PathBuf> = files
        .into_iter()
        .filter(|f| !owners.contains_key(f))
        .collect();
    if dbs.rpm && !rest.is_empty() {
        let found = rpm_owners(&rest);
        owners.extend(found.into_iter().map(|(p, o)| (p, (Source::Rpm, o))));
    }
    for app in apps.iter_mut() {
        if let Some((source, owner)) = owners.remove(&app.path) {
            app.source = source;
            app.package = Some(owner.package);
            app.version = Some(owner.version);
        }
    }
}

/// The installed dpkg packages that own `files`: `info/<pkg>[:<arch>].list` names the files of a
/// package, and `status` says which packages are installed and their version.
fn dpkg_owners(dir: &Path, files: &[PathBuf]) -> HashMap<PathBuf, Owner> {
    let installed = dpkg_installed(&fs::read_to_string(dir.join("status")).unwrap_or_default());
    let mut owners = HashMap::new();
    for (list, _) in crate::entries(&dir.join("info")) {
        let name = file_name(&list);
        let Some(package) = name.strip_suffix(".list") else {
            continue;
        };
        let package = package.split(':').next().unwrap_or(package);
        let Some(version) = installed.get(package) else {
            continue;
        };
        let text = fs::read_to_string(&list).unwrap_or_default();
        for line in text.lines() {
            if let Some(file) = files.iter().find(|f| f.as_os_str() == line) {
                owners.insert(
                    file.clone(),
                    Owner {
                        package: package.to_string(),
                        version: version.clone(),
                    },
                );
            }
        }
    }
    owners
}

/// The version of each installed package of a dpkg `status` file. A removed package whose
/// config files are left (`deinstall ok config-files`) is not installed.
fn dpkg_installed(status: &str) -> HashMap<String, String> {
    status
        .split("\n\n")
        .filter_map(|stanza| {
            let field = |key: &str| {
                stanza
                    .lines()
                    .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
                    .map(str::trim)
            };
            if field("Status")? != "install ok installed" {
                return None;
            }
            Some((field("Package")?.to_string(), field("Version")?.to_string()))
        })
        .collect()
}

/// The pacman packages of `local` that own `files`: each package folder has a `desc` with
/// `%NAME%` and `%VERSION%`, and a `files` list of paths without the leading `/`.
fn pacman_owners(local: &Path, files: &[PathBuf]) -> HashMap<PathBuf, Owner> {
    let mut owners = HashMap::new();
    for (dir, meta) in crate::entries(local) {
        if !meta.is_dir() {
            continue;
        }
        let desc = fs::read_to_string(dir.join("desc")).unwrap_or_default();
        let value = |key: &str| {
            let mut lines = desc.lines();
            lines.find(|l| *l == key)?;
            lines.next().map(str::to_string)
        };
        let (Some(package), Some(version)) = (value("%NAME%"), value("%VERSION%")) else {
            continue;
        };
        let list = fs::read_to_string(dir.join("files")).unwrap_or_default();
        for line in list.lines() {
            if let Some(file) = files
                .iter()
                .find(|f| f.strip_prefix("/").is_ok_and(|r| r.as_os_str() == line))
            {
                owners.insert(
                    file.clone(),
                    Owner {
                        package: package.clone(),
                        version: version.clone(),
                    },
                );
            }
        }
    }
    owners
}

const RPM_FORMAT: &str = "%{NAME}\t%{VERSION}-%{RELEASE}\n";

/// The rpm packages that own `files`, from one `rpm -qf` call. rpm reads its database without
/// root.
fn rpm_owners(files: &[PathBuf]) -> HashMap<PathBuf, Owner> {
    let output = std::process::Command::new("rpm")
        .args(["-qf", "--queryformat", RPM_FORMAT])
        .args(files)
        .stdin(std::process::Stdio::null())
        .output();
    match output {
        Ok(out) => parse_rpm(files, &String::from_utf8_lossy(&out.stdout)),
        Err(e) => {
            eprintln!("dclean: cannot ask rpm for the owners of the desktop entries: {e}");
            HashMap::new()
        }
    }
}

/// `rpm -qf` prints one line for each file, in order: `name<TAB>version`, or a note such as
/// `file /x is not owned by any package`.
fn parse_rpm(files: &[PathBuf], stdout: &str) -> HashMap<PathBuf, Owner> {
    files
        .iter()
        .zip(stdout.lines())
        .filter_map(|(file, line)| {
            let (package, version) = line.split_once('\t')?;
            Some((
                file.clone(),
                Owner {
                    package: package.to_string(),
                    version: version.to_string(),
                },
            ))
        })
        .collect()
}

/// The command of the manager that removes `app`. dclean shows it and does not run it.
pub(crate) fn remove_command(app: &InstalledApp) -> Option<String> {
    #[cfg(windows)]
    if app.source == Source::Registry {
        return crate::registry::uninstall_command(&app.id);
    }
    let package = app.package.as_ref()?;
    match app.source {
        Source::Flatpak => Some(format!("flatpak uninstall {package}")),
        Source::Snap => Some(format!("snap remove {package}")),
        Source::Brew => Some(format!("brew uninstall --cask {package}")),
        Source::Deb => Some(format!("sudo apt remove {package}")),
        Source::Pacman => Some(format!("sudo pacman -R {package}")),
        // ponytail: dnf only; offer zypper on openSUSE when users ask.
        Source::Rpm => Some(format!("sudo dnf remove {package}")),
        Source::Bundle | Source::Desktop | Source::AppImage | Source::Registry => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-owner-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn desktop(path: &str) -> InstalledApp {
        InstalledApp {
            id: crate::stem(Path::new(path)),
            name: "Editor".into(),
            version: None,
            path: path.into(),
            source: Source::Desktop,
            package: None,
            scope: Scope::Root,
        }
    }

    type Summary = (String, Source, Option<String>, Option<String>);

    fn summary(apps: &[InstalledApp]) -> Vec<Summary> {
        apps.iter()
            .map(|a| (a.id.clone(), a.source, a.package.clone(), a.version.clone()))
            .collect()
    }

    fn row(id: &str, source: Source, package: Option<&str>, version: Option<&str>) -> Summary {
        (
            id.into(),
            source,
            package.map(Into::into),
            version.map(Into::into),
        )
    }

    const STATUS: &str = "Package: gedit\nStatus: install ok installed\nVersion: 46.2-1\n\n\
Package: oldedit\nStatus: deinstall ok config-files\nVersion: 1.0\n";

    #[test]
    fn owner_from_dpkg_skips_removed_packages_and_unowned_entries() {
        let dir = fixture("dpkg");
        write(&dir.join("status"), STATUS);
        write(
            &dir.join("info/gedit:amd64.list"),
            "/usr\n/usr/share/applications/gedit.desktop\n",
        );
        write(
            &dir.join("info/oldedit.list"),
            "/usr/share/applications/oldedit.desktop\n",
        );
        let mut apps = [
            desktop("/usr/share/applications/gedit.desktop"),
            desktop("/usr/share/applications/oldedit.desktop"),
            desktop("/usr/local/share/applications/mine.desktop"),
        ];
        let dbs = PackageDbs {
            dpkg: Some(dir.clone()),
            ..PackageDbs::default()
        };
        assign_packages(&mut apps, &dbs);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            summary(&apps),
            vec![
                row("gedit", Source::Deb, Some("gedit"), Some("46.2-1")),
                row("oldedit", Source::Desktop, None, None),
                row("mine", Source::Desktop, None, None),
            ]
        );
    }

    #[test]
    fn owner_from_pacman_keeps_two_entries_with_the_same_name_apart() {
        let dir = fixture("pacman");
        write(
            &dir.join("kate-24.08-1/desc"),
            "%NAME%\nkate\n\n%VERSION%\n24.08-1\n",
        );
        write(
            &dir.join("kate-24.08-1/files"),
            "%FILES%\nusr/\nusr/share/applications/org.kde.kate.desktop\n",
        );
        let mut apps = [
            desktop("/usr/share/applications/org.kde.kate.desktop"),
            desktop("/usr/share/applications/editor.desktop"),
        ];
        let dbs = PackageDbs {
            pacman: Some(dir.clone()),
            ..PackageDbs::default()
        };
        assign_packages(&mut apps, &dbs);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            summary(&apps),
            vec![
                row(
                    "org.kde.kate",
                    Source::Pacman,
                    Some("kate"),
                    Some("24.08-1")
                ),
                row("editor", Source::Desktop, None, None),
            ]
        );
    }

    #[test]
    fn owner_from_rpm_output_skips_an_unowned_file() {
        let files = [
            PathBuf::from("/usr/share/applications/firefox.desktop"),
            PathBuf::from("/usr/share/applications/mine.desktop"),
        ];
        let stdout = "firefox\t133.0-1.fc41\n\
file /usr/share/applications/mine.desktop is not owned by any package\n";
        let owners = parse_rpm(&files, stdout);

        assert_eq!(owners.len(), 1);
        assert_eq!(
            owners[&files[0]],
            Owner {
                package: "firefox".into(),
                version: "133.0-1.fc41".into()
            }
        );
    }

    fn cask(room: &Path, token: &str, version: &str, json: Option<&str>) {
        fs::create_dir_all(room.join(token).join(version)).unwrap();
        if let Some(json) = json {
            let stamp =
                format!("{token}/.metadata/{version}/20261201000000.000/Casks/{token}.json");
            write(&room.join(stamp), json);
        }
    }

    fn bundle(path: &str) -> InstalledApp {
        let name = crate::stem(Path::new(path));
        InstalledApp {
            id: format!("org.{}", name.to_lowercase()),
            name,
            version: Some("0.1".into()),
            path: path.into(),
            source: Source::Bundle,
            package: None,
            scope: Scope::User,
        }
    }

    #[test]
    fn brew_casks_claim_their_bundles_and_list_the_others_at_the_caskroom() {
        let room = fixture("caskroom");
        let firefox = r#"{"artifacts":[{"app":["Firefox.app"]},{"zap":[]}]}"#;
        cask(&room, "firefox", "133.0", Some(firefox));
        let font = r#"{"artifacts":[{"font":["Fira.ttf"]}]}"#;
        cask(&room, "font-fira", "6.2", Some(font));
        cask(&room, "broken", "1.0", Some("not json"));
        cask(&room, "nometa", "2.0", None);
        let gone = r#"{"artifacts":[{"app":["Gone.app"]}]}"#;
        cask(&room, "gone", "3.0", Some(gone));
        let mut apps = vec![
            bundle("/Applications/Firefox.app"),
            bundle("/Applications/nometa.app"),
        ];
        assign_casks(&mut apps, std::slice::from_ref(&room));
        let found = summary(&apps);
        let paths: Vec<_> = apps.iter().map(|a| a.path.clone()).collect();
        fs::remove_dir_all(&room).unwrap();

        assert_eq!(
            found,
            vec![
                row("org.firefox", Source::Brew, Some("firefox"), Some("133.0")),
                row("org.nometa", Source::Bundle, None, Some("0.1")),
                row("broken", Source::Brew, Some("broken"), Some("1.0")),
                row("font-fira", Source::Brew, Some("font-fira"), Some("6.2")),
                row("gone", Source::Brew, Some("gone"), Some("3.0")),
                row("nometa", Source::Brew, Some("nometa"), Some("2.0")),
            ]
        );
        assert_eq!(paths[0], PathBuf::from("/Applications/Firefox.app"));
        assert_eq!(paths[4], room.join("gone"));
    }
}
