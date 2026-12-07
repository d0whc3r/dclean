//! The live link for the MCP server: a Unix socket in the config directory.
//! A background thread accepts connections, reads one JSON line `GuiRequest`, hands
//! it to the app through a channel, and writes the app's `GuiResponse` as one line.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use dclean_core::ipc::{GuiRequest, GuiResponse, socket_path};

/// A request from a client and the way back to it.
pub type Request = (GuiRequest, mpsc::Sender<GuiResponse>);

/// Removes the socket file when the app closes.
pub struct Link {
    path: PathBuf,
}

impl Drop for Link {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

const TIMEOUT: Duration = Duration::from_secs(5);
const MAX_LINE: u64 = 64 * 1024;

/// Binds the socket and starts the accept thread. Fails when another app already listens.
pub fn start(config_dir: &Path) -> std::io::Result<(Link, async_channel::Receiver<Request>)> {
    std::fs::create_dir_all(config_dir)?;
    let path = socket_path(config_dir);
    if path.exists() {
        if UnixStream::connect(&path).is_ok() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AddrInUse,
                format!("another dclean app listens on {}", path.display()),
            ));
        }
        std::fs::remove_file(&path)?; // stale socket of an app that did not exit cleanly
    }
    let listener = UnixListener::bind(&path)?;
    // Only this user may drive the app.
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    let (tx, rx) = async_channel::unbounded();
    std::thread::Builder::new()
        .name("dclean-ipc".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                if serve(stream, &tx).is_err() && tx.is_closed() {
                    break;
                }
            }
        })?;
    Ok((Link { path }, rx))
}

/// Serves one connection: one request line, one response line.
fn serve(stream: UnixStream, tx: &async_channel::Sender<Request>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let mut line = String::new();
    BufReader::new((&stream).take(MAX_LINE)).read_line(&mut line)?;
    let response = match serde_json::from_str::<GuiRequest>(&line) {
        Ok(req) => {
            let (reply_tx, reply_rx) = mpsc::channel();
            tx.send_blocking((req, reply_tx))
                .map_err(|_| std::io::Error::other("the app closed"))?;
            reply_rx
                .recv_timeout(TIMEOUT)
                .unwrap_or_else(|_| GuiResponse::Error {
                    message: "the app did not answer".into(),
                })
        }
        Err(e) => GuiResponse::Error {
            message: format!("bad request: {e}"),
        },
    };
    let mut out = serde_json::to_string(&response).map_err(std::io::Error::other)?;
    out.push('\n');
    (&stream).write_all(out.as_bytes())
}
