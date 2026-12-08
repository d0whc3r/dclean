//! The MCP tab: the `[mcp]` settings and their keys, the usage stats, and the recent tool calls.

use dclean_app::{McpCall, McpStats, McpStatus, clean_line};
use dclean_core::format_size;
use ratatui::style::Stylize;
use ratatui::text::{Line, Text};

use crate::model::{Confirm, Effect, Model, Pending};
use crate::overview::sparkline;

/// What the MCP tab shows.
#[derive(Debug, Clone)]
pub struct McpPage {
    pub status: McpStatus,
    pub stats: McpStats,
    pub calls: Vec<McpCall>,
}

/// A setting of `[mcp]` that a key switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpSwitch {
    Enabled,
    AllowTrash,
    GuiLink,
}

impl Model {
    /// Switches one setting. Turning on the Trash moves asks first.
    pub(crate) fn mcp_switch(&mut self, switch: McpSwitch) -> Vec<Effect> {
        let Some(page) = &self.mcp else {
            self.message = Some("the MCP settings are not read yet".into());
            return Vec::new();
        };
        let mut config = page.status.config.clone();
        match switch {
            McpSwitch::Enabled => config.enabled = !config.enabled,
            McpSwitch::GuiLink => config.gui_link = !config.gui_link,
            McpSwitch::AllowTrash if config.allow_trash => config.allow_trash = false,
            McpSwitch::AllowTrash => {
                config.allow_trash = true;
                self.confirm = Some(Confirm {
                    pending: Pending::AllowTrash(config),
                    bytes: 0,
                    typed: String::new(),
                    size: None,
                });
                return Vec::new();
            }
        }
        vec![Effect::SetMcp(config)]
    }
}

/// An RFC 3339 time as "YYYY-MM-DD HH:MM:SS".
fn time(at: &str) -> String {
    at.replace('T', " ").trim_end_matches('Z').to_owned()
}

/// The text of the MCP tab.
pub fn mcp_text(m: &Model) -> Text<'static> {
    let Some(page) = &m.mcp else {
        return Text::from("Reading the MCP settings and calls.");
    };
    let config = &page.status.config;
    let on = |b: bool| if b { "on " } else { "off" };
    let live = if page.status.link_live {
        "live"
    } else {
        "not live"
    };
    let mut lines = vec![
        Line::from(format!(
            "Server:      {}  e switches it; dclean mcp starts only when it is on",
            on(config.enabled)
        )),
        Line::from(format!(
            "Trash moves: {}  t switches it; an AI client can move files to the Trash",
            on(config.allow_trash)
        )),
        Line::from(format!(
            "GUI link:    {}  g switches it; the socket is {live}",
            on(config.gui_link)
        )),
        Line::from("             The MCP server reads the settings when it starts.").dim(),
        Line::from(format!("Register:    {}", page.status.register_command)),
        Line::from(""),
    ];
    let stats = &page.stats;
    if stats.calls == 0 {
        lines.push(Line::from("No AI client called the MCP server yet."));
        return Text::from(lines);
    }
    lines.push(Line::from(format!(
        "Calls:       {} by AI clients, {} failed, {} moved to the Trash",
        stats.calls,
        stats.errors,
        format_size(stats.trashed_bytes)
    )));
    if let Some(last) = &stats.last_call {
        lines.push(Line::from(format!(
            "Last call:   {} at {}, {}",
            clean_line(&last.tool),
            time(&last.at),
            if last.ok { "ok" } else { "failed" }
        )));
    }
    let per_day: Vec<u64> = stats.by_day.iter().map(|d| u64::from(d.calls)).collect();
    lines.push(Line::from(format!(
        "By day:      {}  from {} to {}",
        sparkline(&per_day, m.ascii),
        stats.by_day.first().map_or("", |d| d.day.as_str()),
        stats.by_day.last().map_or("", |d| d.day.as_str())
    )));
    lines.push(Line::from(""));
    lines.push(Line::from("By tool:").bold());
    for t in &stats.tools {
        lines.push(Line::from(format!(
            "  {:<16} {:>5} calls {:>4} failed {:>10}  last {}",
            clean_line(&t.tool),
            t.calls,
            t.errors,
            format_size(t.trashed_bytes),
            time(&t.last_at)
        )));
    }
    lines.push(Line::from(""));
    lines.push(Line::from("Recent calls:").bold());
    for call in &page.calls {
        let line = Line::from(format!(
            "  {}  {:<16} {}  {}",
            time(&call.at),
            clean_line(&call.tool),
            if call.ok { "ok    " } else { "failed" },
            clean_line(&call.args)
        ));
        lines.push(if call.ok { line } else { line.red() });
        if let Some(error) = &call.error {
            lines.push(Line::from(format!("      {}", clean_line(error))).dim());
        }
    }
    Text::from(lines)
}

#[cfg(test)]
mod tests {
    use dclean_app::{McpDay, McpToolStats};
    use dclean_core::McpConfig;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::model::tests::press;
    use crate::model::{Action, Load, Loaded, Tab};

    fn on_mcp() -> Model {
        let mut m = Model::new("/home/u".into(), true, false);
        assert_eq!(m.update(Action::Tab(Tab::Mcp)), [Effect::Load(Load::Mcp)]);
        let call = McpCall {
            id: 1,
            at: "2026-12-07T10:05:00Z".into(),
            tool: "trash".into(),
            args: "/home/u/web/node_modules".into(),
            ok: false,
            error: Some("moving to the Trash is off".into()),
            trashed_bytes: 0,
        };
        m.update(Action::Loaded(Loaded::Mcp(Box::new(McpPage {
            status: McpStatus {
                config: McpConfig {
                    enabled: true,
                    allow_trash: false,
                    gui_link: true,
                },
                register_command: "claude mcp add dclean -- dclean mcp".into(),
                binary: "dclean".into(),
                link_live: false,
            },
            stats: McpStats {
                calls: 3,
                errors: 1,
                trashed_bytes: 300 << 20,
                last_call: Some(call.clone()),
                tools: vec![McpToolStats {
                    tool: "trash".into(),
                    calls: 3,
                    errors: 1,
                    trashed_bytes: 300 << 20,
                    last_at: call.at.clone(),
                }],
                by_day: vec![McpDay {
                    day: "2026-12-07".into(),
                    calls: 3,
                    errors: 1,
                    trashed_bytes: 300 << 20,
                }],
            },
            calls: vec![call],
        }))));
        m
    }

    fn draw(m: &mut Model) -> String {
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).expect("test terminal");
        terminal.draw(|f| crate::ui::render(f, m)).expect("draw");
        terminal.backend().to_string()
    }

    #[test]
    fn mcp_tab_shows_the_status_the_stats_and_the_recent_calls() {
        let screen = draw(&mut on_mcp());

        for text in [
            "[8 MCP]",
            "Server:      on ",
            "Trash moves: off",
            "the socket is not live",
            "claude mcp add dclean -- dclean mcp",
            "3 by AI clients, 1 failed, 300.0 MiB moved to the Trash",
            "Last call:   trash at 2026-12-07 10:05:00, failed",
            "trash                3 calls    1 failed",
            "2026-12-07 10:05:00  trash            failed  /home/u/web/node_modules",
            "moving to the Trash is off",
        ] {
            assert!(screen.contains(text), "{text:?} in\n{screen}");
        }
    }

    #[test]
    fn mcp_keys_switch_the_settings_and_trash_asks_first() {
        let mut m = on_mcp();
        let config = |enabled, allow_trash, gui_link| {
            vec![Effect::SetMcp(McpConfig {
                enabled,
                allow_trash,
                gui_link,
            })]
        };

        assert_eq!(press(&mut m, "e"), config(false, false, true));
        assert_eq!(press(&mut m, "g"), config(true, false, false));
        assert!(press(&mut m, "t").is_empty(), "Trash moves ask first");
        assert!(draw(&mut m).contains("Let AI clients move files"));
        assert!(press(&mut m, "n").is_empty());
        assert!(m.confirm.is_none(), "n cancels and writes nothing");
        assert!(press(&mut m, "t").is_empty());
        assert_eq!(press(&mut m, "y"), config(true, true, true));
    }

    #[test]
    fn mcp_tab_scrolls_with_j_and_k() {
        let mut m = on_mcp();
        let top = |m: &mut Model| draw(m).lines().nth(2).unwrap_or_default().to_owned();
        assert!(top(&mut m).contains("Server:"));

        press(&mut m, "j");
        assert!(
            top(&mut m).contains("Trash moves:"),
            "j scrolls one line down"
        );
        press(&mut m, "k");
        press(&mut m, "k");
        assert!(top(&mut m).contains("Server:"), "k stops at the top");
    }

    #[test]
    fn mcp_keys_wait_for_the_settings() {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::Tab(Tab::Mcp));
        assert!(press(&mut m, "e").is_empty());
        assert!(draw(&mut m).contains("Reading the MCP settings"));
    }
}
