//! The GUI link: serves `gui.sock` ([`crate::ipc`]) for the MCP `gui_*` tools. A request
//! goes to the UI as [`Event::GuiCommand`], and the answer is the state that the UI reports
//! back with [`App::report_ui_state`].

use std::fs;
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::PoisonError;
use std::time::Duration;
#[cfg(windows)]
use uds_windows::{UnixListener, UnixStream};

use crate::ipc::{self, GuiRequest, GuiResponse, GuiState};
use crate::{App, AppError, Event};

const TIMEOUT: Duration = Duration::from_secs(5);
const MAX_LINE: u64 = 64 * 1024;
/// How long a request waits for the report of the UI after the command.
const REPORT_WAIT: Duration = Duration::from_secs(1);
const NOT_OPEN: &str = "the dclean UI is not open";

/// The socket file of a running GUI link. Dropping it removes the file.
#[derive(Debug)]
pub struct GuiLink {
    path: PathBuf,
}

impl GuiLink {
    /// Removes the socket file, so the MCP tools see at once that no app answers.
    pub fn close(&self) {
        let _ = fs::remove_file(&self.path);
    }
}

impl Drop for GuiLink {
    fn drop(&mut self) {
        self.close();
    }
}

fn error(message: impl Into<String>) -> GuiResponse {
    GuiResponse::Error {
        message: message.into(),
    }
}

impl App {
    /// Serves `gui.sock` in the config folder on a thread when `[mcp] enabled` and `gui_link`
    /// are on; `None` when they are off. Fails when another process answers on the socket.
    pub fn serve_gui_link(&self) -> Result<Option<GuiLink>, AppError> {
        let mcp = self.lock().config.mcp.clone();
        if !(mcp.enabled && mcp.gui_link) {
            return Ok(None);
        }
        let path = ipc::socket_path(&self.0.dir);
        let at = |e: io::Error| AppError::new(format!("{}: {e}", path.display()));
        if UnixStream::connect(&path).is_ok() {
            return Err(AppError::new(format!(
                "{}: another dclean app serves the GUI link",
                path.display()
            )));
        }
        fs::create_dir_all(&self.0.dir).map_err(at)?;
        match fs::remove_file(&path) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(at(e)),
            _ => {}
        }
        let listener = UnixListener::bind(&path).map_err(at)?;
        // On Windows the config folder in the profile of the user keeps others out.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(at)?;
        }
        let link = GuiLink { path };
        let app = self.clone();
        std::thread::Builder::new()
            .name("dclean-gui-link".into())
            .spawn(move || {
                // ponytail: one client at a time, each bounded by TIMEOUT; a thread per client if the MCP tools ever overlap.
                for stream in listener.incoming().flatten() {
                    if let Err(e) = app.answer(&stream) {
                        eprintln!("dclean: GUI link: {e}");
                    }
                }
            })?;
        Ok(Some(link))
    }

    /// Stores what the UI shows now and wakes a request that waits for it.
    pub fn report_ui_state(&self, state: GuiState) {
        let mut st = self.lock();
        st.ui = Some(state);
        st.ui_reports += 1;
        drop(st);
        self.0.ui_reported.notify_all();
    }

    fn answer(&self, stream: &UnixStream) -> io::Result<()> {
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        let mut line = String::new();
        BufReader::new(stream.take(MAX_LINE)).read_line(&mut line)?;
        let response = if line.len() as u64 == MAX_LINE && !line.ends_with('\n') {
            error("the request is longer than 64 KiB")
        } else {
            match serde_json::from_str(&line) {
                Ok(req) => self.gui_request(req),
                Err(e) => error(format!("bad request: {e}")),
            }
        };
        let mut out = serde_json::to_string(&response)?;
        out.push('\n');
        let mut writer = stream;
        writer.write_all(out.as_bytes())
    }

    fn gui_request(&self, req: GuiRequest) -> GuiResponse {
        // ponytail: a closed window or browser tab leaves its last report; a heartbeat would detect it.
        let Some(seen) = ({
            let st = self.lock();
            st.ui.as_ref().map(|_| st.ui_reports)
        }) else {
            return error(NOT_OPEN);
        };
        let command = req != GuiRequest::State;
        if let GuiRequest::Navigate { section } = &req {
            let st = self.lock();
            let sections = st
                .ui
                .as_ref()
                .map(|ui| ui.sections.as_slice())
                .unwrap_or_default();
            if !sections.contains(section) {
                return error(format!(
                    "no section {section:?}: the UI has {}",
                    sections.join(", ")
                ));
            }
        }
        if command {
            if let GuiRequest::Rescan { root } = &req {
                let root = root.as_ref().map(|r| r.display().to_string());
                if let Err(e) = self.start_scan(root) {
                    return error(e.message);
                }
            }
            (self.0.emit)(Event::GuiCommand(req));
        }
        let mut st = self.lock();
        if command {
            st = self
                .0
                .ui_reported
                .wait_timeout_while(st, REPORT_WAIT, |s| s.ui_reports == seen)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        let mut state = st.ui.clone().unwrap_or_default();
        state.root.clone_from(&st.root);
        state.scanning = st.scanning;
        GuiResponse::Ok { state }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex, mpsc};

    use dclean_core::Config;

    use crate::ipc::request;

    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        // Short: a socket path has a limit of about 100 bytes.
        let dir = std::env::temp_dir().join(format!("dcl-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// An app with the link on, and a channel of the commands that it emits.
    fn linked_app(dir: &std::path::Path) -> (App, mpsc::Receiver<GuiRequest>) {
        let mut config = Config::default();
        config.mcp.enabled = true;
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let emit: crate::Emit = Arc::new(move |event| {
            if let Event::GuiCommand(req) = event {
                let _ = tx.lock().unwrap().send(req);
            }
        });
        (crate::test_app(config, dir.to_path_buf(), emit), rx)
    }

    fn ui_with_sections() -> GuiState {
        GuiState {
            section: "overview".into(),
            sections: vec!["overview".into(), "cleanup".into()],
            ..GuiState::default()
        }
    }

    fn navigate(section: &str) -> GuiRequest {
        GuiRequest::Navigate {
            section: section.into(),
        }
    }

    #[test]
    fn navigate_to_unknown_section_is_refused() {
        let dir = temp_dir("nav");
        let (app, commands) = linked_app(&dir);
        let _link = app.serve_gui_link().unwrap().unwrap();
        app.report_ui_state(ui_with_sections());

        let reply = request(&dir, &navigate("nope")).unwrap();
        let sent = commands.try_recv().is_ok();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            reply,
            error(r#"no section "nope": the UI has overview, cleanup"#)
        );
        assert!(!sent, "a refused request must not reach the UI");
    }

    #[test]
    fn a_filter_of_another_shape_is_refused() {
        let dir = temp_dir("filter");
        let (app, commands) = linked_app(&dir);
        let _link = app.serve_gui_link().unwrap().unwrap();
        app.report_ui_state(ui_with_sections());

        let mut stream = UnixStream::connect(ipc::socket_path(&dir)).unwrap();
        stream
            .write_all(b"{\"cmd\":\"set_filter\",\"filter\":{\"safety\":[\"risky\"]}}\n")
            .unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        let reply: GuiResponse = serde_json::from_str(&line).unwrap();
        let sent = commands.try_recv().is_ok();
        fs::remove_dir_all(&dir).unwrap();

        assert!(
            matches!(&reply, GuiResponse::Error { message } if message.starts_with("bad request")),
            "{reply:?}"
        );
        assert!(!sent, "a refused request must not reach the UI");
    }

    #[cfg(unix)]
    #[test]
    fn a_command_reaches_the_ui_and_the_answer_has_its_report() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("link");
        let (app, commands) = linked_app(&dir);
        let link = app.serve_gui_link().unwrap().unwrap();
        let mode = fs::metadata(ipc::socket_path(&dir))
            .unwrap()
            .permissions()
            .mode();
        let busy = app.serve_gui_link().unwrap_err();
        app.report_ui_state(ui_with_sections());

        // A fake UI: it applies the command and reports the new section.
        let ui = app.clone();
        let fake = std::thread::spawn(move || {
            if let Ok(GuiRequest::Navigate { section }) = commands.recv() {
                ui.report_ui_state(GuiState {
                    section,
                    ..ui_with_sections()
                });
            }
        });
        let reply = request(&dir, &navigate("cleanup")).unwrap();
        fake.join().unwrap();
        drop(link);
        let removed = !ipc::socket_path(&dir).exists();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(mode & 0o777, 0o600);
        assert!(busy.message.contains("another dclean app"));
        let GuiResponse::Ok { state } = reply else {
            panic!("expected Ok, got {reply:?}");
        };
        assert_eq!(state.section, "cleanup");
        assert!(removed);
    }

    #[test]
    fn a_request_without_an_open_ui_is_refused() {
        let dir = temp_dir("noui");
        let (app, commands) = linked_app(&dir);
        let _link = app.serve_gui_link().unwrap().unwrap();

        let reply = request(&dir, &navigate("rules")).unwrap();
        let sent = commands.try_recv().is_ok();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(reply, error(NOT_OPEN));
        assert!(!sent);
    }

    #[test]
    fn the_link_is_off_without_mcp_enabled() {
        let app = crate::test_app(Config::default(), temp_dir("off"), Arc::new(|_| {}));
        assert!(app.serve_gui_link().unwrap().is_none());
    }
}
