//! The MCP section: the `[mcp]` settings, the state of the GUI link, and the recorded tool calls.

use dclean_core::McpConfig;

use crate::ipc::{self, GuiRequest};
use crate::{App, AppError, McpCall, McpStats, McpStatus};

impl App {
    /// Records one call of an MCP tool in `history.db`; `error` is `None` for a success. `args`
    /// is a short summary of the arguments. A long tool name, summary, or error is cut.
    pub fn record_mcp_call(&self, tool: &str, args: &str, error: Option<&str>, trashed_bytes: u64) {
        self.history_store()
            .record_mcp_call(tool, args, error, trashed_bytes);
    }

    /// The totals of the recorded MCP calls: by tool, by day, and the last call.
    pub fn mcp_stats(&self) -> Result<McpStats, AppError> {
        Ok(self.history_store().mcp_stats()?)
    }

    /// The newest `limit` MCP calls, newest first.
    pub fn mcp_calls(&self, limit: u32) -> Result<Vec<McpCall>, AppError> {
        Ok(self.history_store().mcp_calls(limit)?)
    }

    /// Writes `[mcp]` in config.toml and keeps the other sections. The MCP server and the GUI
    /// link read it when they start.
    pub fn set_mcp_config(&self, mcp: McpConfig) -> Result<(), AppError> {
        let _write = self.lock_config_write();
        let mut config = self.lock().config.clone();
        config.mcp = mcp;
        config.save_to(&self.0.dir)?;
        self.lock().config = config;
        Ok(())
    }

    /// The `[mcp]` settings, the registration command, and whether an app answers on the GUI
    /// link socket now.
    pub fn mcp_status(&self) -> McpStatus {
        // The guard ends here: the GUI link of this app locks the state to answer.
        let config = self.lock().config.mcp.clone();
        let binary = crate::dclean_binary();
        McpStatus {
            config,
            register_command: crate::mcp_clients::claude_code_command(&binary),
            binary,
            link_live: ipc::request(&self.0.dir, &GuiRequest::State).is_ok(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use dclean_core::Config;

    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-mcp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn app(dir: &std::path::Path, config: Config) -> App {
        crate::test_app(config, dir.to_path_buf(), Arc::new(|_| {}))
    }

    #[test]
    fn mcp_calls_count_errors_and_trashed_bytes_per_tool_and_day() {
        let dir = temp_dir("stats");
        let app = app(&dir, Config::default());
        app.record_mcp_call("scan", "~/src", None, 0);
        app.record_mcp_call("trash", "/a, /b", None, 300);
        app.record_mcp_call("trash", "/c", Some("moving to the Trash is off"), 0);
        let stats = app.mcp_stats().unwrap();
        drop(app);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            (stats.calls, stats.errors, stats.trashed_bytes),
            (3, 1, 300)
        );
        let trash = &stats.tools[0];
        assert_eq!(
            (
                trash.tool.as_str(),
                trash.calls,
                trash.errors,
                trash.trashed_bytes
            ),
            ("trash", 2, 1, 300),
            "the most called tool first"
        );
        assert_eq!(
            (stats.tools[1].tool.as_str(), stats.tools[1].errors),
            ("scan", 0)
        );
        assert_eq!(stats.by_day.len(), 1);
        assert_eq!((stats.by_day[0].calls, stats.by_day[0].errors), (3, 1));
        let last = stats.last_call.unwrap();
        assert_eq!(
            (last.tool.as_str(), last.ok, last.error.as_deref()),
            ("trash", false, Some("moving to the Trash is off"))
        );
    }

    #[test]
    fn mcp_calls_list_newest_first_with_bounded_texts() {
        let dir = temp_dir("list");
        let app = app(&dir, Config::default());
        app.record_mcp_call("list_rules", "", None, 0);
        app.record_mcp_call("explain_path", &"x".repeat(500), None, 0);
        app.record_mcp_call(&"t".repeat(300), "", Some(&"e".repeat(300)), 0);
        let calls = app.mcp_calls(10).unwrap();
        let one = app.mcp_calls(1).unwrap();
        drop(app);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(calls.len(), 3);
        assert_eq!(calls[0].tool.chars().count(), 200);
        assert_eq!(
            calls[0].error.as_ref().map(|e| e.chars().count()),
            Some(200)
        );
        let calls = &calls[1..];
        assert_eq!(calls[0].tool, "explain_path");
        assert_eq!(calls[0].args.chars().count(), 200);
        assert!(calls[0].args.ends_with('…'));
        assert!(calls[1].ok && calls[1].at.ends_with('Z'));
        assert_eq!(one.len(), 1);
    }

    #[test]
    fn mcp_config_is_written_and_keeps_the_other_sections() {
        let dir = temp_dir("config");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("config.toml"),
            "protected = [\"~/keep\"]\n[scan]\nroots = [\"~/src\"]\n",
        )
        .unwrap();
        let app = app(&dir, Config::load_from(&dir).unwrap());
        app.set_mcp_config(McpConfig {
            enabled: true,
            allow_trash: true,
            gui_link: false,
        })
        .unwrap();
        let text = std::fs::read_to_string(dir.join("config.toml")).unwrap();
        let saved = Config::load_from(&dir).unwrap();
        let status = app.mcp_status();
        drop(app);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(text.contains("[mcp]\nenabled = true"), "{text}");
        assert_eq!(
            (saved.mcp.enabled, saved.mcp.allow_trash, saved.mcp.gui_link),
            (true, true, false)
        );
        assert_eq!(saved.protected, ["~/keep"]);
        assert_eq!(saved.scan.roots, ["~/src"]);
        assert_eq!(status.config, saved.mcp);
    }

    #[test]
    fn mcp_config_status_has_the_command_and_a_live_link_only_while_served() {
        let dir = temp_dir("status");
        let mut config = Config::default();
        config.mcp.enabled = true;
        let app = app(&dir, config);

        let before = app.mcp_status();
        // A socket file with no app behind it is not live.
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(ipc::socket_path(&dir), "").unwrap();
        let stale = app.mcp_status().link_live;
        let link = app.serve_gui_link().unwrap().unwrap();
        let served = app.mcp_status().link_live;
        drop(link);
        let closed = app.mcp_status().link_live;
        drop(app);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(
            before
                .register_command
                .starts_with("claude mcp add --transport stdio --scope user dclean -- "),
            "{}",
            before.register_command
        );
        assert!(!before.link_live);
        assert!(!stale);
        assert!(served);
        assert!(!closed);
    }
}
