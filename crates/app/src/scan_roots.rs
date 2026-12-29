//! The saved scan roots: `[scan] roots` of config.toml, for the scope picker.

use dclean_core::expand_home;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::{App, AppError};

/// A folder of `[scan] roots`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ScanRoot {
    /// The path as config.toml writes it, `~` included.
    pub path: String,
    /// False when the folder is missing now, for example on a disconnected volume.
    pub exists: bool,
}

/// True when `a` and `b` name the same folder after `~` expands; a trailing `/` does not count.
fn same_root(a: &str, b: &str) -> bool {
    expand_home(a) == expand_home(b)
}

impl App {
    /// The saved scan roots, in the order of config.toml. The first one is the default root.
    pub fn scan_roots(&self) -> Vec<ScanRoot> {
        let roots = self.lock().config.scan.roots.clone();
        with_exists(roots)
    }

    /// Appends an absolute folder, or a `~/` path, to `[scan] roots`. Refuses a duplicate.
    pub fn add_scan_root(&self, path: &str) -> Result<Vec<ScanRoot>, AppError> {
        let path = validate_scan_root(path)?;
        self.write_roots(|roots| {
            if roots.iter().any(|r| same_root(r, path)) {
                return Err(AppError::new(format!("{path} is already a saved root")));
            }
            roots.push(path.into());
            Ok(())
        })
    }

    /// Makes an existing saved root, or a valid new folder, the first entry of `[scan] roots`
    /// (the default scan folder).
    pub fn set_default_scan_root(&self, path: &str) -> Result<Vec<ScanRoot>, AppError> {
        let path = validate_scan_root(path)?;
        self.write_roots(|roots| {
            if let Some(pos) = roots.iter().position(|r| same_root(r, path)) {
                let saved = roots.remove(pos);
                roots.insert(0, saved);
            } else {
                roots.insert(0, path.into());
            }
            Ok(())
        })
    }

    /// Removes a root from `[scan] roots`; a missing folder can go too.
    pub fn remove_scan_root(&self, path: &str) -> Result<Vec<ScanRoot>, AppError> {
        self.write_roots(|roots| {
            let before = roots.len();
            roots.retain(|r| !same_root(r, path));
            if roots.len() == before {
                return Err(AppError::new(format!("{path} is not a saved root")));
            }
            Ok(())
        })
    }

    /// Changes `[scan] roots` with `change` and writes config.toml with the other sections kept.
    fn write_roots(
        &self,
        change: impl FnOnce(&mut Vec<String>) -> Result<(), AppError>,
    ) -> Result<Vec<ScanRoot>, AppError> {
        let roots = {
            let _write = self.lock_config_write();
            let mut config = self.lock().config.clone();
            change(&mut config.scan.roots)?;
            config.save_to(&self.0.dir)?;
            let roots = config.scan.roots.clone();
            self.lock().config = config;
            roots
        };
        Ok(with_exists(roots))
    }
}

/// Checks that `path` is an existing absolute or `~/` folder and returns the trimmed input.
fn validate_scan_root(path: &str) -> Result<&str, AppError> {
    let path = path.trim();
    let full = expand_home(path);
    if !full.is_absolute() {
        return Err(AppError::new(format!(
            "{path}: give an absolute path or a ~/ path"
        )));
    }
    if !full.is_dir() {
        return Err(AppError::new(format!("{path}: not a folder")));
    }
    Ok(path)
}

/// Checks each root on disk, outside the locks: a hung network mount must not block other commands.
fn with_exists(roots: Vec<String>) -> Vec<ScanRoot> {
    roots
        .into_iter()
        .map(|path| ScanRoot {
            exists: expand_home(&path).is_dir(),
            path,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use dclean_core::{Config, ScanConfig};

    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-roots-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("work")).unwrap();
        dunce::canonicalize(&dir).unwrap()
    }

    fn app(dir: &Path, config: Config) -> App {
        crate::test_app(config, dir.join("config"), Arc::new(|_| {}))
    }

    #[test]
    fn scan_roots_add_persist_and_keep_other_sections() {
        let dir = temp("add");
        let work = dir.join("work").display().to_string();
        let config = Config {
            protected: vec!["/keep".into()],
            scan: ScanConfig {
                roots: vec!["/no/such/volume".into()],
            },
            ..Config::default()
        };
        let app = app(&dir, config);

        let roots = app.add_scan_root(&format!(" {work} ")).unwrap();
        let reloaded = Config::load_from(&dir.join("config")).unwrap();
        let after_restart = self::app(&dir, reloaded.clone()).scan_roots();
        std::fs::remove_dir_all(&dir).unwrap();

        let expected = vec![
            ScanRoot {
                path: "/no/such/volume".into(),
                exists: false,
            },
            ScanRoot {
                path: work.clone(),
                exists: true,
            },
        ];
        assert_eq!(roots, expected);
        assert_eq!(after_restart, expected);
        assert_eq!(reloaded.protected, ["/keep"]);
        // The first root stays the default root.
        assert_eq!(reloaded.scan.default_root(), Path::new("/no/such/volume"));
    }

    #[test]
    fn scan_roots_refuse_a_duplicate_and_a_path_that_is_not_a_folder() {
        let dir = temp("dup");
        let work = dir.join("work").display().to_string();
        std::fs::write(dir.join("file"), "x").unwrap();
        let app = app(&dir, Config::default());

        app.add_scan_root(&work).unwrap();
        let twice = app.add_scan_root(&format!("{work}/")).unwrap_err().message;
        let file = app.add_scan_root(&dir.join("file").display().to_string());
        let missing = app.add_scan_root(&dir.join("gone").display().to_string());
        let relative = app.add_scan_root("work").unwrap_err().message;
        let roots = app.scan_roots();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(twice.ends_with("is already a saved root"), "{twice}");
        assert!(file.unwrap_err().message.ends_with("not a folder"));
        assert!(missing.unwrap_err().message.ends_with("not a folder"));
        assert!(relative.contains("absolute"), "{relative}");
        assert_eq!(roots.len(), 1);
    }

    #[test]
    fn scan_roots_refuse_the_absolute_form_of_a_saved_home_root() {
        let home = expand_home("~");
        let dir = temp("home");
        let app = app(&dir, Config::default());

        app.add_scan_root("~/").unwrap();
        let twice = app.add_scan_root(&home.display().to_string());
        std::fs::remove_dir_all(&dir).unwrap();

        let twice = twice.unwrap_err().message;
        assert!(twice.ends_with("is already a saved root"), "{twice}");
    }

    #[test]
    fn scan_roots_remove_a_missing_root_and_refuse_an_unknown_one() {
        let dir = temp("remove");
        let config = Config {
            scan: ScanConfig {
                roots: vec!["/no/such/volume/".into(), "~/x".into()],
            },
            ..Config::default()
        };
        let app = app(&dir, config);

        let roots = app.remove_scan_root("/no/such/volume").unwrap();
        let unknown = app.remove_scan_root("/other").unwrap_err().message;
        let saved = Config::load_from(&dir.join("config")).unwrap().scan.roots;
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            roots.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            ["~/x"]
        );
        assert_eq!(saved, ["~/x"]);
        assert!(unknown.ends_with("is not a saved root"), "{unknown}");
    }

    #[test]
    fn scan_roots_return_the_write_error_and_keep_the_list() {
        let dir = temp("write");
        let work = dir.join("work").display().to_string();
        // A folder where config.toml should be makes the write fail.
        std::fs::create_dir_all(dir.join("config/config.toml")).unwrap();
        let app = app(&dir, Config::default());

        let error = app.add_scan_root(&work).unwrap_err().message;
        let roots = app.scan_roots();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(error.contains("config.toml"), "{error}");
        assert!(roots.is_empty());
    }

    #[test]
    fn set_default_scan_root_promotes_existing_inserts_new_and_refuses_invalid() {
        let dir = temp("default");
        let work = dir.join("work").display().to_string();
        let other = dir.join("other");
        std::fs::create_dir_all(&other).unwrap();
        let other_str = other.display().to_string();
        std::fs::write(dir.join("file"), "x").unwrap();

        let config = Config {
            scan: ScanConfig {
                roots: vec!["/no/such/volume".into(), work.clone()],
            },
            ..Config::default()
        };
        let app = app(&dir, config);
        assert_eq!(app.get_state().version, env!("CARGO_PKG_VERSION"));

        // Promote an existing saved root to index 0.
        let promoted = app.set_default_scan_root(&format!("{work}/")).unwrap();
        assert_eq!(
            promoted.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            [work.as_str(), "/no/such/volume"]
        );

        // Insert a new valid folder directly as default.
        let inserted = app.set_default_scan_root(&other_str).unwrap();
        assert_eq!(
            inserted.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            [other_str.as_str(), work.as_str(), "/no/such/volume"]
        );
        let reloaded = Config::load_from(&dir.join("config")).unwrap();
        assert_eq!(reloaded.scan.default_root(), other);

        // Invalid paths are refused without changing the saved list.
        let relative = app.set_default_scan_root("work").unwrap_err().message;
        let file = app
            .set_default_scan_root(&dir.join("file").display().to_string())
            .unwrap_err()
            .message;
        let missing = app
            .set_default_scan_root(&dir.join("gone").display().to_string())
            .unwrap_err()
            .message;
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(relative.contains("absolute"), "{relative}");
        assert!(file.ends_with("not a folder"), "{file}");
        assert!(missing.ends_with("not a folder"), "{missing}");
    }
}
