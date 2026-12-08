//! The Worktrees tab: the linked worktrees of the last scan, with the state and evidence of each.

use dclean_core::{Worktree, format_size};
use ratatui::layout::Constraint;
use ratatui::style::Stylize;
use ratatui::text::{Line, Span};
use ratatui::widgets::Cell;

use crate::model::Model;
use dclean_app::clean_line;

/// The title, header, widths, and rows of the Worktrees tab.
pub fn worktrees_table<'a>(
    m: &Model,
    visible: &[usize],
    filter: &str,
) -> (
    String,
    Vec<&'static str>,
    Vec<Constraint>,
    Vec<Vec<Cell<'a>>>,
) {
    let rows = m.worktrees.as_deref().unwrap_or_default();
    let cells = visible
        .iter()
        .map(|&i| {
            let w = &rows[i];
            let state = Span::from(w.state.label());
            vec![
                Cell::from(format!("{:>10}", format_size(w.size))),
                Cell::from(if w.state.cleanable() {
                    state.green()
                } else {
                    state
                }),
                Cell::from(clean_line(w.branch.as_deref().unwrap_or("(detached)"))),
                Cell::from(m.path(&w.path.to_string_lossy())),
            ]
        })
        .collect();
    (
        format!(" Worktrees{filter} "),
        vec!["size", "state", "branch", "path"],
        vec![
            Constraint::Length(10),
            Constraint::Length(10),
            Constraint::Length(20),
            Constraint::Fill(1),
        ],
        cells,
    )
}

/// The lines of the details pane of worktree `w`.
pub fn worktree_lines(m: &Model, w: &Worktree, lines: &mut Vec<Line<'_>>) {
    let mut add = |k: &str, v: String| {
        lines.push(Line::from(vec![
            Span::from(format!("{k}: ")).bold(),
            Span::from(v),
        ]));
    };
    add("state", w.state.label().into());
    add("evidence", clean_line(&w.evidence));
    add("repo", m.path(&w.repo.to_string_lossy()));
    add("head", w.head.chars().take(12).collect());
    let note = if w.state.cleanable() {
        "Finished: dclean worktrees --remove or the app removes it with git worktree remove."
    } else {
        "Not done: the Cleanup tab cleans only its build artifacts."
    };
    lines.push(Line::from(note).dim());
}
