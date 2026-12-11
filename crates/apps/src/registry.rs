//! The programs of the uninstall keys of the Windows registry: the list of Settings > Apps.

use std::path::PathBuf;

use winreg::enums::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
};
use winreg::{HKEY, RegKey};

use crate::{InstalledApp, Scope, Source};

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

/// The views of the uninstall keys, by the prefix of the id of their programs: the 64-bit and the
/// 32-bit programs of the machine, then the programs of the user.
const VIEWS: [(&str, HKEY, u32); 3] = [
    ("HKLM", HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
    ("HKLM32", HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
    ("HKCU", HKEY_CURRENT_USER, 0),
];

/// The programs that Settings lists. The id of each one is `<view>\<subkey>`.
pub(crate) fn apps() -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    for (view, hkey, flags) in VIEWS {
        let Ok(root) = RegKey::predef(hkey).open_subkey_with_flags(UNINSTALL, KEY_READ | flags)
        else {
            continue;
        };
        for name in root.enum_keys().flatten() {
            if let Ok(key) = root.open_subkey_with_flags(&name, KEY_READ | flags) {
                apps.extend(read(&key, format!(r"{view}\{name}")));
            }
        }
    }
    apps
}

/// The uninstall command of the program `id`, from its `UninstallString`.
pub(crate) fn uninstall_command(id: &str) -> Option<String> {
    let (view, name) = id.split_once('\\')?;
    let (_, hkey, flags) = VIEWS.into_iter().find(|(v, ..)| *v == view)?;
    let key = RegKey::predef(hkey)
        .open_subkey_with_flags(format!(r"{UNINSTALL}\{name}"), KEY_READ | flags)
        .ok()?;
    text(&key, "UninstallString")
}

fn text(key: &RegKey, name: &str) -> Option<String> {
    key.get_value::<String, _>(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// The program of one uninstall key, or `None` for an entry that Settings hides: a system
/// component, an update of another program, or an entry without a name or an uninstaller.
fn read(key: &RegKey, id: String) -> Option<InstalledApp> {
    let hidden = key
        .get_value::<u32, _>("SystemComponent")
        .is_ok_and(|v| v == 1)
        || text(key, "ParentKeyName").is_some()
        || text(key, "UninstallString").is_none();
    if hidden {
        return None;
    }
    Some(InstalledApp {
        name: text(key, "DisplayName")?,
        version: text(key, "DisplayVersion"),
        // An empty path when the entry names no folder: the app then has no size of its own.
        path: text(key, "InstallLocation")
            .map(|p| PathBuf::from(p.trim_matches('"')))
            .unwrap_or_default(),
        source: Source::Registry,
        package: None,
        scope: if id.starts_with("HKCU") {
            Scope::User
        } else {
            Scope::Root
        },
        id,
    })
}
