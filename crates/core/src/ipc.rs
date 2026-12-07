//! Live link between the dclean UI and other processes (the MCP server).
//!
//! The Tauri app or `dclean web` listens on a Unix socket in the config directory. Each request and each
//! response is one line of JSON.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::Error;

pub fn socket_path(config_dir: &Path) -> PathBuf {
    config_dir.join("gui.sock")
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, specta::Type)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum GuiRequest {
    State,
    /// `section` is the id of a section of the UI, one of [`GuiState::sections`].
    Navigate {
        section: String,
    },
    /// `filter` is the JSON of `dclean_app::Filter`. The link passes it to the UI as is.
    SetFilter {
        filter: serde_json::Value,
    },
    Select {
        paths: Vec<PathBuf>,
    },
    Rescan {
        root: Option<PathBuf>,
    },
}

/// What the app shows now.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize, specta::Type)]
pub struct GuiState {
    /// The id of the section on screen.
    pub section: String,
    /// The ids of the sections of the UI, in tab order.
    pub sections: Vec<String>,
    pub root: PathBuf,
    pub scanning: bool,
    /// The filters on screen, the JSON of `dclean_app::Filter`.
    pub filter: serde_json::Value,
    /// Number of candidates that the filters show.
    pub shown: usize,
    pub selected: Vec<PathBuf>,
    pub selected_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum GuiResponse {
    Ok { state: GuiState },
    Error { message: String },
}

/// Sends one request to the running app. Fails when the app is not open.
pub fn request(config_dir: &Path, req: &GuiRequest) -> Result<GuiResponse, Error> {
    let path = socket_path(config_dir);
    let stream = UnixStream::connect(&path).map_err(|e| Error::io(&path, e))?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
    let mut line = serde_json::to_string(req).map_err(|e| Error::Other(e.to_string()))?;
    line.push('\n');
    (&stream)
        .write_all(line.as_bytes())
        .map_err(|e| Error::io(&path, e))?;
    let mut reply = String::new();
    BufReader::new(&stream)
        .read_line(&mut reply)
        .map_err(|e| Error::io(&path, e))?;
    serde_json::from_str(&reply).map_err(|e| Error::Other(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_format_is_tagged_json() {
        let req = GuiRequest::Navigate {
            section: "cleanup".into(),
        };
        assert_eq!(
            serde_json::to_string(&req).unwrap(),
            r#"{"cmd":"navigate","section":"cleanup"}"#
        );
        let back: GuiRequest = serde_json::from_str(r#"{"cmd":"state"}"#).unwrap();
        assert_eq!(back, GuiRequest::State);
    }
}
