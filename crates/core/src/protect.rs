//! The deny list: the paths that no rule and no cleanup may name, whatever a rule file says.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

/// The filesystem root and the system trees. The deny list holds each one and each folder
/// directly in it, not the paths deeper below, so `/var/cache/apt/archives` stays allowed.
#[cfg(not(windows))]
const SYSTEM_TREES: [&str; 11] = [
    "/",
    "/usr",
    "/bin",
    "/sbin",
    "/etc",
    "/var",
    "/opt",
    "/System",
    "/Library",
    "/Applications",
    "/private",
];
#[cfg(windows)]
const SYSTEM_TREES: [&str; 3] = [r"C:\", r"C:\Windows", r"C:\Program Files"];

/// Why the deny list refuses `path`, or `None` when a cleanup may name it. `real` is the
/// canonical form of `path` when it exists, and `home` is the home folder. The check compares
/// `path` and `real` with the home folder and the system trees, each as written and canonical,
/// so `/var` matches `/private/var` on macOS, and a symlinked home matches its target.
pub(crate) fn deny_reason(path: &Path, real: Option<&Path>, home: &Path) -> Option<&'static str> {
    if !home.is_absolute() {
        return Some("the home folder is unknown: HOME is empty or not an absolute path");
    }
    if holds_replacement_char(path.as_os_str()) {
        return Some(
            "the path holds U+FFFD, the mark of a name that is not valid UTF-8, so it can name another folder",
        );
    }
    let forms = |p: &Path| [Some(p.to_path_buf()), dunce::canonicalize(p).ok()];
    let homes: Vec<PathBuf> = forms(home).into_iter().flatten().collect();
    let trees: Vec<PathBuf> = SYSTEM_TREES
        .iter()
        .flat_map(|t| forms(Path::new(t)))
        .flatten()
        .collect();
    for p in std::iter::once(path).chain(real) {
        if !p.components().any(|c| matches!(c, Component::Normal(_))) {
            return Some("it is the filesystem root");
        }
        if homes.iter().any(|h| h.starts_with(p)) {
            return Some("it is the home folder or holds it");
        }
        if trees.iter().any(|t| p == t || p.parent() == Some(t)) {
            return Some("it is a system folder or a folder directly in one");
        }
    }
    None
}

/// True when `name` holds U+FFFD, the character that a lossy conversion puts in place of the
/// bytes of a name that is not valid UTF-8.
pub(crate) fn holds_replacement_char(name: &OsStr) -> bool {
    let mark = "\u{FFFD}".as_bytes();
    name.as_encoded_bytes()
        .windows(mark.len())
        .any(|w| w == mark)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_home_refuses_every_path() {
        assert!(deny_reason(Path::new("/tmp/x"), None, Path::new("")).is_some());
    }
}
