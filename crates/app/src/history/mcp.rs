//! `mcp_calls`: one row for each call of an MCP tool, for the MCP section.

use rusqlite::params;

use super::{Store, now, time};
use crate::{McpCall, McpDay, McpStats, McpToolStats};

/// The longest tool name, argument summary, or error that is stored, in characters.
const TEXT_CHARS: usize = 200;

/// `text` cut to [`TEXT_CHARS`], with "…" at the end of a cut text.
fn bounded(text: &str) -> String {
    if text.chars().count() > TEXT_CHARS {
        text.chars().take(TEXT_CHARS - 1).chain(['…']).collect()
    } else {
        text.to_owned()
    }
}

impl Store {
    /// Records one call; `error` is `None` for a success.
    pub fn record_mcp_call(&self, tool: &str, args: &str, error: Option<&str>, trashed_bytes: u64) {
        let Some(db) = &self.db else { return };
        let result = db.execute(
            "INSERT INTO mcp_calls (at, tool, ok, error, trashed_bytes, args)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                now(),
                bounded(tool),
                error.is_none(),
                error.map(bounded),
                trashed_bytes,
                bounded(args)
            ],
        );
        if let Err(e) = result {
            eprintln!("dclean: cannot record the MCP call {}: {e}", bounded(tool));
        }
    }

    /// The newest `limit` calls, newest first.
    pub fn mcp_calls(&self, limit: u32) -> Result<Vec<McpCall>, rusqlite::Error> {
        let Some(db) = &self.db else {
            return Ok(Vec::new());
        };
        db.prepare_cached(
            "SELECT id, at, tool, args, ok, error, trashed_bytes FROM mcp_calls
             ORDER BY at DESC, id DESC LIMIT ?1",
        )?
        .query_map([limit], |r| {
            Ok(McpCall {
                id: r.get(0)?,
                at: time(r.get(1)?),
                tool: r.get(2)?,
                args: r.get(3)?,
                ok: r.get(4)?,
                error: r.get(5)?,
                trashed_bytes: r.get(6)?,
            })
        })?
        .collect()
    }

    /// The totals of every call, by tool and by day.
    pub fn mcp_stats(&self) -> Result<McpStats, rusqlite::Error> {
        let Some(db) = &self.db else {
            return Ok(McpStats::default());
        };
        let tools: Vec<McpToolStats> = db
            .prepare(
                "SELECT tool, COUNT(*), SUM(NOT ok), SUM(trashed_bytes), MAX(at) FROM mcp_calls
                 GROUP BY tool ORDER BY 2 DESC, 1",
            )?
            .query_map([], |r| {
                Ok(McpToolStats {
                    tool: r.get(0)?,
                    calls: r.get(1)?,
                    errors: r.get(2)?,
                    trashed_bytes: r.get(3)?,
                    last_at: time(r.get(4)?),
                })
            })?
            .collect::<Result<_, _>>()?;
        let by_day = db
            .prepare(
                "SELECT date(at, 'unixepoch') AS d, COUNT(*), SUM(NOT ok), SUM(trashed_bytes)
                 FROM mcp_calls GROUP BY d ORDER BY d",
            )?
            .query_map([], |r| {
                Ok(McpDay {
                    day: r.get(0)?,
                    calls: r.get(1)?,
                    errors: r.get(2)?,
                    trashed_bytes: r.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(McpStats {
            calls: tools.iter().map(|t| t.calls).sum(),
            errors: tools.iter().map(|t| t.errors).sum(),
            trashed_bytes: tools.iter().map(|t| t.trashed_bytes).sum(),
            last_call: self.mcp_calls(1)?.pop(),
            tools,
            by_day,
        })
    }
}
