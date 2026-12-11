//! The leftovers of apps removed outside dclean: folders named after a bundle id that no
//! installed app has, in a small allowlist of macOS user cache folders. A read-only report.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::{Confidence, Roots, confidence, list_apps, size_of};

/// The leftover folders of `Roots` that the report reads. Preferences, containers, and group
/// containers are left out: other apps and the system share them.
const LOCATIONS: [&str; 4] = [
    "Caches",
    "HTTPStorages",
    "WebKit",
    "Saved Application State",
];

/// A folder named after an app that no installed app has.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, Type)]
pub struct OrphanLeftover {
    pub path: PathBuf,
    /// The leftover folder that holds it, for example `Caches`.
    pub location: String,
    /// The bundle id that the folder name gives.
    pub id: String,
    /// Allocated size on disk in bytes.
    pub size: u64,
    /// `high` for a full reverse-DNS id (three labels or more) that shares no prefix, no vendor
    /// (the first two labels), and no name with an installed app, and `low` otherwise.
    pub confidence: Confidence,
}

/// The result of [`orphan_leftovers`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize, Type)]
pub struct OrphanReport {
    /// `false` on Linux: the report reads macOS folders only.
    pub supported: bool,
    /// Largest first.
    pub items: Vec<OrphanLeftover>,
    /// Why the report is incomplete: the folders that cannot be read. When an app folder cannot
    /// be read, `items` is empty, because an app in it can own any of them.
    pub incomplete: Vec<String>,
}

/// The id of the entry `name` of `location`, when it names an app.
fn entry_id<'a>(location: &str, name: &'a str) -> Option<&'a str> {
    let id = if location == "Saved Application State" {
        name.strip_suffix(".savedState")?
    } else {
        name
    };
    let apple = id
        .get(..10)
        .is_some_and(|p| p.eq_ignore_ascii_case("com.apple."));
    (id.contains('.') && !apple).then_some(id)
}

/// Three or more labels of letters, digits, `-`, or `_`, as in `com.vendor.App`.
fn full_id(id: &str) -> bool {
    let labels: Vec<&str> = id.split('.').collect();
    labels.len() >= 3
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
}

/// The first two labels: `com.vendor`.
fn vendor(id: &str) -> String {
    id.to_lowercase()
        .split('.')
        .take(2)
        .collect::<Vec<_>>()
        .join(".")
}

/// Prefixes of SDKs that many apps share a cache folder of: such an id names no one app.
// ponytail: a short hand-made list; add a prefix when users report a shared SDK folder rated high.
const SHARED_SDKS: [&str; 2] = ["com.crashlytics.", "com.plausiblelabs."];

/// The folders of the [`LOCATIONS`] of `roots` named after an app that no app of the app folders
/// of `roots` has. Reads only; never follows a symlink.
pub fn orphan_leftovers(roots: &Roots) -> OrphanReport {
    let mut incomplete: Vec<String> = roots
        .app_dirs
        .iter()
        .filter_map(|dir| match fs::read_dir(dir) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                Some(format!("cannot read the app folder {}: {e}", dir.display()))
            }
            _ => None,
        })
        .collect();
    // ponytail: only the app folders themselves are checked; an unreadable subfolder (Utilities) is not reported.
    if !incomplete.is_empty() {
        return OrphanReport {
            supported: true,
            items: Vec::new(),
            incomplete,
        };
    }
    let apps = list_apps(roots);
    let mut items = Vec::new();
    for dir in &roots.leftover_dirs {
        let Some(location) = dir.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        if !LOCATIONS.contains(&location.as_str()) {
            continue;
        }
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => {
                incomplete.push(format!("cannot read {}: {e}", dir.display()));
                continue;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    incomplete.push(format!("cannot read {}: {e}", dir.display()));
                    continue;
                }
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(id) = entry_id(&location, &name) else {
                continue;
            };
            let path = entry.path();
            let meta = match fs::symlink_metadata(&path) {
                Ok(meta) => meta,
                Err(e) => {
                    incomplete.push(format!("cannot read {}: {e}", path.display()));
                    continue;
                }
            };
            if !meta.is_dir() {
                continue;
            }
            let related: Vec<Confidence> = apps.iter().filter_map(|a| confidence(id, a)).collect();
            if related.contains(&Confidence::High) {
                continue;
            }
            let lower = id.to_lowercase();
            let unique = full_id(id)
                && related.is_empty()
                && !apps.iter().any(|a| vendor(&a.id) == vendor(id))
                && !SHARED_SDKS.iter().any(|p| lower.starts_with(p));
            let (size, partial) = size_of(&path, &meta);
            incomplete.extend(partial.map(|p| p.to_string()));
            items.push(OrphanLeftover {
                path,
                location: location.clone(),
                id: id.to_string(),
                size,
                confidence: if unique {
                    Confidence::High
                } else {
                    Confidence::Low
                },
            });
        }
    }
    items.sort_by_key(|i| std::cmp::Reverse(i.size));
    OrphanReport {
        supported: true,
        items,
        incomplete,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::tests::{fixture, write};

    fn bundle(apps: &Path, name: &str, id: &str) {
        write(
            &apps.join(format!("{name}.app/Contents/Info.plist")),
            &format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{id}</string>
<key>CFBundleName</key><string>{name}</string>
</dict></plist>"#
            ),
        );
    }

    fn roots(dir: &Path) -> Roots {
        let lib = dir.join("Library");
        Roots {
            app_dirs: vec![dir.join("Applications"), dir.join("home/Applications")],
            leftover_dirs: [
                "Caches",
                "HTTPStorages",
                "WebKit",
                "Saved Application State",
                "Preferences",
                "Group Containers",
                "Application Support",
            ]
            .iter()
            .map(|d| lib.join(d))
            .collect(),
            ..Roots::default()
        }
    }

    fn found(report: &OrphanReport) -> Vec<(&str, &str, Confidence)> {
        let mut found: Vec<_> = report
            .items
            .iter()
            .map(|i| (i.location.as_str(), i.id.as_str(), i.confidence))
            .collect();
        found.sort();
        found
    }

    #[cfg(unix)]
    #[test]
    fn orphan_leftovers_reports_removed_apps_in_the_allowlist() {
        let dir = fixture("orphans");
        let apps = dir.join("Applications");
        bundle(&apps, "Kept", "com.example.Kept");
        let lib = dir.join("Library");
        write(
            &lib.join("Caches/com.gone.Editor/cache.db"),
            &"c".repeat(16384),
        );
        write(&lib.join("HTTPStorages/com.gone.Editor/h"), "h");
        write(&lib.join("WebKit/com.gone.Viewer/w"), "w");
        write(
            &lib.join("Saved Application State/com.gone.Editor.savedState/s"),
            "s",
        );
        write(&lib.join("Saved Application State/com.gone.Other/s"), "s");
        write(&lib.join("Caches/com.example.Kept/k"), "k");
        write(&lib.join("Caches/com.example.Kept.helper/k"), "k");
        write(&lib.join("Caches/com.apple.Safari/a"), "a");
        write(&lib.join("Caches/Homebrew/b"), "b");
        write(&lib.join("Caches/com.gone.File"), "file");
        write(&lib.join("Preferences/com.gone.Editor.plist"), "p");
        write(&lib.join("Group Containers/TEAM.com.gone.Editor/g"), "g");
        write(&lib.join("Application Support/com.gone.Editor/d"), "d");
        let outside = dir.join("outside");
        write(&outside.join("big"), "x");
        std::os::unix::fs::symlink(&outside, lib.join("Caches/com.gone.Linked")).unwrap();

        let report = orphan_leftovers(&roots(&dir));
        fs::remove_dir_all(&dir).unwrap();

        assert!(report.supported);
        assert_eq!(report.incomplete, Vec::<String>::new());
        assert_eq!(
            found(&report),
            [
                ("Caches", "com.gone.Editor", Confidence::High),
                ("HTTPStorages", "com.gone.Editor", Confidence::High),
                (
                    "Saved Application State",
                    "com.gone.Editor",
                    Confidence::High
                ),
                ("WebKit", "com.gone.Viewer", Confidence::High),
            ]
        );
        assert_eq!(report.items[0].id, "com.gone.Editor", "largest first");
        assert!(report.items[0].size >= 16384, "the folder is measured");
        assert_eq!(report.items[0].path, lib.join("Caches/com.gone.Editor"));
    }

    #[test]
    fn orphan_leftovers_partial_skips_a_second_copy_and_rates_ambiguous_ids_low() {
        let dir = fixture("orphans-copy");
        bundle(&dir.join("home/Applications"), "Editor", "com.gone.Editor");
        bundle(&dir.join("Applications"), "Tool", "com.vendor.Tool");
        let caches = dir.join("Library/Caches");
        for name in [
            "com.gone.Editor",
            "com.vendor.Tool2",
            "com.vendor.Other",
            "org.short",
            "com.free.App",
            "org.acme.ToolCache",
            "com.crashlytics.data",
        ] {
            write(&caches.join(name).join("x"), "x");
        }

        let report = orphan_leftovers(&roots(&dir));
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            found(&report),
            [
                ("Caches", "com.crashlytics.data", Confidence::Low),
                ("Caches", "com.free.App", Confidence::High),
                ("Caches", "com.vendor.Other", Confidence::Low),
                ("Caches", "com.vendor.Tool2", Confidence::Low),
                ("Caches", "org.acme.ToolCache", Confidence::Low),
                ("Caches", "org.short", Confidence::Low),
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn orphan_leftovers_partial_unreadable_folders_make_the_report_incomplete() {
        use std::os::unix::fs::PermissionsExt;
        let dir = fixture("orphans-denied");
        let lib = dir.join("Library");
        write(&lib.join("Caches/com.gone.Editor/x"), "x");
        write(&lib.join("WebKit/com.gone.Viewer/x"), "x");
        let closed = |path: &Path, mode| {
            fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
        };
        closed(&lib.join("WebKit"), 0o000);
        let roots = roots(&dir);

        let caches_only = orphan_leftovers(&roots);
        fs::create_dir_all(dir.join("Applications")).unwrap();
        closed(&dir.join("Applications"), 0o000);
        let apps_unread = orphan_leftovers(&roots);
        closed(&dir.join("Applications"), 0o755);
        closed(&lib.join("WebKit"), 0o755);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            found(&caches_only),
            [("Caches", "com.gone.Editor", Confidence::High)]
        );
        assert_eq!(caches_only.incomplete.len(), 1);
        assert!(
            caches_only.incomplete[0].contains("WebKit"),
            "{:?}",
            caches_only.incomplete
        );
        assert!(
            apps_unread.items.is_empty(),
            "no absence without the app folder"
        );
        assert!(
            apps_unread.incomplete[0].starts_with("cannot read the app folder"),
            "{:?}",
            apps_unread.incomplete
        );
    }
}
