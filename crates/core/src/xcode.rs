//! Xcode DeviceSupport and Archives: a global path of either folder lists each version folder or
//! archive as its own candidate, whatever the rule, with a guard that keeps the newest version of
//! each OS and every archive.
//!
//! The layouts follow DevCleaner for Xcode
//! (https://github.com/vashpan/xcode-dev-cleaner/blob/master/DevCleaner/Model/XcodeFiles.swift):
//! `~/Library/Developer/Xcode/<OS> DeviceSupport/[<device> ]<version>[ (<build>)][ <arch>]`, and
//! `~/Library/Developer/Xcode/Archives/<date>/<name>.xcarchive` with an `Info.plist`.

use std::io::Read;
use std::path::{Path, PathBuf};

use crate::{Guard, XcodeArchive};

/// The end of the name of a DeviceSupport folder, after the OS family.
const DEVICE_SUPPORT: &str = " DeviceSupport";

fn name_of(path: Option<&Path>) -> Option<String> {
    Some(path?.file_name()?.to_string_lossy().into_owned())
}

/// True for `<...>/Xcode/Archives`.
fn is_archives(path: &Path) -> bool {
    name_of(Some(path)).as_deref() == Some("Archives")
        && name_of(path.parent()).as_deref() == Some("Xcode")
}

/// The entries that a global rule lists for `path`, one of its paths, whatever the rule: each
/// version folder of a DeviceSupport folder, each archive of `Xcode/Archives`, or `path`.
pub(crate) fn entries(path: PathBuf) -> Vec<PathBuf> {
    if name_of(Some(&path)).is_some_and(|n| n.ends_with(DEVICE_SUPPORT)) {
        real_dirs(&path).collect()
    } else if is_archives(&path) {
        real_dirs(&path)
            .flat_map(|date| real_dirs(&date))
            .filter(|a| a.extension().is_some_and(|e| e == "xcarchive"))
            .collect()
    } else {
        vec![path]
    }
}

/// The guard of `path`, read from the disk now, when it is a version folder of a DeviceSupport
/// folder or an archive of `Xcode/Archives`; `None` for another path.
pub(crate) fn guard(path: &Path) -> Option<Guard> {
    let parent = path.parent();
    if name_of(parent).is_some_and(|n| n.ends_with(DEVICE_SUPPORT)) {
        Some(device_support_guard(path))
    } else if path.extension().is_some_and(|e| e == "xcarchive")
        && parent.and_then(Path::parent).is_some_and(is_archives)
    {
        Some(archive_guard(path))
    } else {
        None
    }
}

/// The real folders in `dir`, without symlinks and hidden entries.
fn real_dirs(dir: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
}

/// The OS version in a DeviceSupport folder name, as numbers without trailing zeros, and as
/// written. `None` when the name does not follow the layout of the module docs.
fn parse_version(name: &str) -> Option<(Vec<u32>, String)> {
    let mut words: Vec<&str> = name.split_whitespace().collect();
    let numbers = |w: &str| -> Option<Vec<u32>> {
        let parts: Vec<u32> = w
            .split('.')
            .map(|p| p.parse().ok())
            .collect::<Option<_>>()?;
        (parts.len() <= 4).then_some(parts)
    };
    let at = (0..words.len().min(2)).find(|&i| numbers(words[i]).is_some())?;
    let version = words[at];
    let rest = words.split_off(at + 1);
    let build_ok = |w: &str| {
        w.strip_prefix('(')
            .and_then(|w| w.strip_suffix(')'))
            .is_some_and(|b| !b.is_empty() && b.chars().all(|c| c.is_ascii_alphanumeric()))
    };
    let arch_ok = |w: &str| w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let rest_ok = match rest.as_slice() {
        [] => true,
        [build] => build_ok(build),
        [build, arch] => build_ok(build) && arch_ok(arch),
        _ => false,
    };
    if !rest_ok {
        return None;
    }
    let mut key = numbers(version)?;
    while key.len() > 1 && key.last() == Some(&0) {
        key.pop();
    }
    Some((key, version.to_owned()))
}

fn device_support_guard(path: &Path) -> Guard {
    let family = path
        .parent()
        .and_then(Path::file_name)
        .map(|n| {
            n.to_string_lossy()
                .trim_end_matches(" DeviceSupport")
                .to_owned()
        })
        .unwrap_or_default();
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    let Some((key, version)) = name.as_deref().and_then(parse_version) else {
        return Guard::DeviceSupport {
            family,
            version: None,
            newest: false,
        };
    };
    let newest = path.parent().is_none_or(|parent| {
        real_dirs(parent)
            .filter_map(|p| parse_version(&p.file_name()?.to_string_lossy()))
            .all(|(other, _)| other <= key)
    });
    Guard::DeviceSupport {
        family,
        version: Some(version),
        newest,
    }
}

/// The largest `Info.plist` that dclean reads.
const PLIST_LIMIT: u64 = 1 << 20;

fn archive_guard(path: &Path) -> Guard {
    let mut xml = String::new();
    let plist = path.join("Info.plist");
    if std::fs::symlink_metadata(&plist).is_ok_and(|m| m.is_file()) {
        let read =
            std::fs::File::open(&plist).and_then(|f| f.take(PLIST_LIMIT).read_to_string(&mut xml));
        // A binary plist is not UTF-8 (InvalidData): dclean uses the folder date without a note.
        if let Err(e) = read
            && e.kind() != std::io::ErrorKind::InvalidData
        {
            eprintln!("{}: cannot read: {e}", plist.display());
        }
    }
    let value = |key: &str| plist_value(&xml, key);
    let folder_date = path
        .parent()
        .and_then(Path::file_name)
        .map(|n| n.to_string_lossy().into_owned());
    Guard::Archive(Box::new(XcodeArchive {
        name: value("Name"),
        version: value("CFBundleShortVersionString"),
        build: value("CFBundleVersion"),
        date: value("CreationDate").or(folder_date),
    }))
}

/// The `<string>` or `<date>` value of the first `<key>` named `key` in an XML plist.
// ponytail: a text search, not an XML parser: it keeps entities such as &amp; and reads the first
// key of that name at any depth. The keys of an archive are unique; use the plist crate if not.
fn plist_value(xml: &str, key: &str) -> Option<String> {
    let tag = format!("<key>{key}</key>");
    let rest = xml[xml.find(&tag)? + tag.len()..].trim_start();
    let (kind, rest) = rest.strip_prefix('<')?.split_once('>')?;
    let (value, _) = rest.split_once('<')?;
    (matches!(kind, "string" | "date") && !value.trim().is_empty()).then(|| value.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Config, Error, Method, Rule, cache_candidates, candidate_at, clean};
    use std::fs;

    fn temp(name: &str) -> PathBuf {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-xcode-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The built-in rule `id` with its paths moved from the home folder to `home`.
    fn rule_in(id: &str, home: &Path) -> Rule {
        let mut rule = crate::rules::builtin_rules()
            .into_iter()
            .find(|r| r.id == id)
            .unwrap();
        for p in &mut rule.paths {
            *p = home.join(p.trim_start_matches("~/")).display().to_string();
        }
        rule
    }

    fn folder(path: &Path) {
        fs::create_dir_all(path).unwrap();
        fs::write(path.join("Symbols"), vec![1u8; 8192]).unwrap();
    }

    fn version_of(guard: &Option<Guard>) -> (Option<String>, bool) {
        match guard {
            Some(Guard::DeviceSupport {
                version, newest, ..
            }) => (version.clone(), *newest),
            other => panic!("not a DeviceSupport guard: {other:?}"),
        }
    }

    #[test]
    fn device_support_versions_compare_semantically() {
        let v = |name: &str| parse_version(name).map(|(key, _)| key);
        assert!(
            v("17.10 (21X10)") > v("17.9 (21H9)"),
            "17.10 is newer than 17.9"
        );
        assert_eq!(v("iPhone15,2 17.4 (21E213)"), Some(vec![17, 4]));
        assert_eq!(v("12.3 (16F156) arm64e"), Some(vec![12, 3]));
        assert_eq!(v("Watch2,7 5.2.1 (16U113)"), Some(vec![5, 2, 1]));
        assert_eq!(v("10.16"), Some(vec![10, 16]));
        assert_eq!(
            v("17.0 (21A329)"),
            v("17 (21A329)"),
            "a trailing zero is equal"
        );
        for ambiguous in [
            "Latest",
            "17.4 beta (21E5)",
            "17.4 (21E213",
            "iPhone 15 17.4",
            "",
        ] {
            assert_eq!(v(ambiguous), None, "{ambiguous:?}");
        }
    }

    #[test]
    fn device_support_lists_each_version_and_keeps_the_newest_of_each_os() {
        let home = temp("list");
        let xcode = home.join("Library/Developer/Xcode");
        for name in [
            "17.9 (21H9)",
            "iPhone15,2 17.10 (21X10) arm64e",
            "iPhone14,5 17.10 (21X10)",
            "16.4 (20E247)",
            "Latest",
        ] {
            folder(&xcode.join("iOS DeviceSupport").join(name));
        }
        for name in ["Watch6,1 10.0 (21R355)", "Watch6,1 9.6 (20U73)"] {
            folder(&xcode.join("watchOS DeviceSupport").join(name));
        }
        let rule = rule_in("xcode-device-support", &home);
        let found = cache_candidates(
            std::slice::from_ref(&rule),
            &Config::default(),
            &crate::Steps::plain(),
        );
        fs::remove_dir_all(&home).unwrap();

        let mut seen: Vec<(String, Option<String>, bool)> = found
            .iter()
            .map(|c| {
                assert!(c.size >= 8192, "{c:?}");
                let (version, newest) = version_of(&c.guard);
                let name = c.path.file_name().unwrap().to_string_lossy().into_owned();
                (name, version, newest)
            })
            .collect();
        seen.sort();
        let row = |name: &str, version: Option<&str>, newest| {
            (name.to_owned(), version.map(str::to_owned), newest)
        };
        assert_eq!(
            seen,
            [
                row("16.4 (20E247)", Some("16.4"), false),
                row("17.9 (21H9)", Some("17.9"), false),
                row("Latest", None, false),
                row("Watch6,1 10.0 (21R355)", Some("10.0"), true),
                row("Watch6,1 9.6 (20U73)", Some("9.6"), false),
                row("iPhone14,5 17.10 (21X10)", Some("17.10"), true),
                row("iPhone15,2 17.10 (21X10) arm64e", Some("17.10"), true),
            ]
        );
        let refused = |name: &str| {
            let c = found.iter().find(|c| c.path.ends_with(name)).unwrap();
            c.guard.as_ref().unwrap().refusal().is_some()
        };
        assert!(refused("iPhone15,2 17.10 (21X10) arm64e") && refused("Latest"));
        assert!(refused("iPhone14,5 17.10 (21X10)"), "a tie keeps both");
        assert!(!refused("17.9 (21H9)"), "an older version can be cleaned");
    }

    #[test]
    fn device_support_guard_refuses_the_parent_the_newest_and_a_changed_folder() {
        let home = temp("guard");
        let ios = home.join("Library/Developer/Xcode/iOS DeviceSupport");
        for name in ["17.9 (21H9)", "17.10 (21X10)", "16.4 (20E247)"] {
            folder(&ios.join(name));
        }
        let rules = [rule_in("xcode-device-support", &home)];
        let config = Config::default();
        let parent = candidate_at(&ios, &rules, &config);
        let newest = candidate_at(&ios.join("17.10 (21X10)"), &rules, &config).unwrap();
        let older = candidate_at(&ios.join("17.9 (21H9)"), &rules, &config).unwrap();
        let oldest = candidate_at(&ios.join("16.4 (20E247)"), &rules, &config).unwrap();

        // 17.9 becomes the newest when 17.10 goes; the guard at cleanup start sees it.
        fs::remove_dir_all(ios.join("17.10 (21X10)")).unwrap();
        let became_newest = crate::artifact_guard(&older);
        // A folder replaced since the review has another identity. The old folder moves aside,
        // so the new one cannot reuse its inode, as Linux can do after a delete.
        fs::rename(ios.join("16.4 (20E247)"), home.join("old 16.4")).unwrap();
        folder(&ios.join("16.4 (20E247)"));
        let replaced = crate::artifact_guard(&oldest).refusal().is_none()
            && matches!(
                clean(&oldest, Method::Delete, &crate::Mounts::none()),
                Err(Error::Changed(_))
            );
        let fresh = candidate_at(&ios.join("16.4 (20E247)"), &rules, &config).unwrap();
        let cleaned = fresh.guard.as_ref().unwrap().refusal().is_none()
            && clean(&fresh, Method::Delete, &crate::Mounts::none()).is_ok();
        let gone = !ios.join("16.4 (20E247)").exists();
        fs::remove_dir_all(&home).unwrap();

        let parent = parent.unwrap_err().to_string();
        assert!(parent.contains("no enabled rule"), "{parent}");
        assert!(newest.guard.unwrap().refusal().unwrap().contains("newest"));
        assert_eq!(version_of(&older.guard), (Some("17.9".into()), false));
        assert!(became_newest.refusal().is_some(), "{became_newest:?}");
        assert!(replaced, "the replaced folder is refused");
        assert!(cleaned && gone, "an older, unchanged version is cleaned");
    }

    #[test]
    fn device_support_guard_applies_to_a_user_rule_with_another_id() {
        let home = temp("user-rule");
        let ios = home.join("iOS DeviceSupport");
        for name in ["17.10 (21X10)", "17.9 (21H9)"] {
            folder(&ios.join(name));
        }
        let rule: Rule = toml::from_str(&format!(
            "id = \"my-ds\"\nname = \"My DS\"\nsafety = \"safe\"\npaths = [{:?}]\n",
            ios.display().to_string()
        ))
        .unwrap();
        let rules = [rule];
        let found = cache_candidates(&rules, &Config::default(), &crate::Steps::plain());
        let parent = candidate_at(&ios, &rules, &Config::default());
        let newest = candidate_at(&ios.join("17.10 (21X10)"), &rules, &Config::default()).unwrap();
        fs::remove_dir_all(&home).unwrap();

        assert_eq!(found.len(), 2, "each version, not the folder: {found:?}");
        assert!(found.iter().all(|c| c.rule_id == "my-ds"));
        assert!(
            parent.is_err(),
            "the DeviceSupport folder is not a candidate"
        );
        assert!(newest.guard.unwrap().refusal().unwrap().contains("newest"));
    }

    #[test]
    fn xcode_archives_are_listed_one_by_one_and_never_cleaned() {
        let home = temp("archives");
        let archives = home.join("Library/Developer/Xcode/Archives");
        let shipped = archives.join("2026-03-01/Shop 01-03-2026, 10.00.xcarchive");
        folder(&shipped);
        fs::write(
            shipped.join("Info.plist"),
            "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>\
             <key>ApplicationProperties</key><dict>\
             <key>CFBundleShortVersionString</key><string>2.1</string>\
             <key>CFBundleVersion</key><string>45</string></dict>\
             <key>CreationDate</key><date>2026-03-01T10:00:00Z</date>\
             <key>Name</key><string>Shop</string></dict></plist>",
        )
        .unwrap();
        let bare = archives.join("2026-04-02/Old.xcarchive");
        folder(&bare);
        fs::write(bare.join("Info.plist"), b"bplist00\xff\xfe").unwrap();
        folder(&archives.join("2026-04-02/notes"));
        let rules = [rule_in("xcode-archives", &home)];
        let found = cache_candidates(&rules, &Config::default(), &crate::Steps::plain());
        let parent = candidate_at(&archives, &rules, &Config::default());
        let at = candidate_at(&shipped, &rules, &Config::default()).unwrap();
        fs::remove_dir_all(&home).unwrap();

        assert_eq!(found.len(), 2, "each archive, not the folder: {found:?}");
        let guard_of = |path: &Path| found.iter().find(|c| c.path == path).unwrap().guard.clone();
        assert_eq!(
            guard_of(&shipped),
            Some(Guard::Archive(Box::new(XcodeArchive {
                name: Some("Shop".into()),
                version: Some("2.1".into()),
                build: Some("45".into()),
                date: Some("2026-03-01T10:00:00Z".into()),
            })))
        );
        assert_eq!(
            guard_of(&bare),
            Some(Guard::Archive(Box::new(XcodeArchive {
                name: None,
                version: None,
                build: None,
                date: Some("2026-04-02".into()),
            })))
        );
        assert!(
            found
                .iter()
                .all(|c| c.guard.as_ref().unwrap().refusal().is_some())
        );
        assert!(at.guard.unwrap().refusal().unwrap().contains("dSYM"));
        assert!(parent.is_err(), "the Archives folder is not a candidate");
    }
}
