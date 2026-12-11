//! `list_folders`: the sub-folders of a path, for the folder browser of the web UI.

use dclean_core::expand_home;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::AppError;

/// A sub-folder in a [`FolderList`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Folder {
    pub name: String,
    pub path: String,
    /// False when dclean cannot list this folder.
    pub readable: bool,
}

/// The sub-folders of `path`, sorted by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct FolderList {
    pub path: String,
    /// `None` at `/`.
    pub parent: Option<String>,
    pub folders: Vec<Folder>,
}

/// The sub-folders of `path` (the home folder when `None`). It lists folders only and never
/// follows a symlink: a symlink to a folder is not listed, and a symlink as `path` is refused.
pub fn list_folders(path: Option<&str>) -> Result<FolderList, AppError> {
    let dir = expand_home(path.unwrap_or("~"));
    if !dir.is_absolute() {
        return Err(AppError::new(format!(
            "{} is not an absolute path",
            dir.display()
        )));
    }
    if !std::fs::symlink_metadata(&dir)?.is_dir() {
        return Err(AppError::new(format!("{} is not a folder", dir.display())));
    }
    let mut folders: Vec<Folder> = std::fs::read_dir(&dir)?
        .filter_map(Result::ok)
        // `DirEntry::file_type` does not follow symlinks.
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| {
            let path = e.path();
            Folder {
                name: e.file_name().to_string_lossy().into_owned(),
                readable: std::fs::read_dir(&path).is_ok(),
                path: path.display().to_string(),
            }
        })
        .collect();
    folders.sort_by_key(|f| f.name.to_lowercase());
    Ok(FolderList {
        path: dir.display().to_string(),
        parent: dir.parent().map(|p| p.display().to_string()),
        folders,
    })
}

// The fixture makes a Unix symlink.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn lists_folders_only_and_skips_symlinks() {
        let dir = std::env::temp_dir().join(format!("dclean-folders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("b")).unwrap();
        std::fs::create_dir_all(dir.join("A")).unwrap();
        std::fs::write(dir.join("file.txt"), "x").unwrap();
        std::os::unix::fs::symlink(dir.join("b"), dir.join("link")).unwrap();

        let list = list_folders(Some(dir.to_str().unwrap())).unwrap();
        let names: Vec<&str> = list.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["A", "b"]);
        assert!(list.folders.iter().all(|f| f.readable));
        assert_eq!(list.parent.as_deref(), dir.parent().and_then(Path::to_str));
        assert!(list_folders(Some(dir.join("link").to_str().unwrap())).is_err());
        assert!(list_folders(Some(dir.join("file.txt").to_str().unwrap())).is_err());
        assert!(list_folders(Some("relative")).is_err());

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
