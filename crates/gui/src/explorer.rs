//! The Explorer tab: an ncdu-like list of the focused folder and a squarified treemap
//! of the same folder. Rows and tiles are computed only when the focus or the filter changes.

use std::cmp::Reverse;
use std::ops::Range;

use dclean_core::format_size;
use dclean_core::ipc::Tab;
use gpui_kit::component::{
    Icon, IconName, Sizable,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    h_flex,
    kbd::Kbd,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{DcleanApp, ExplorerRow, measured, panel, segmented, share, swatch, tilde};
use crate::theme::{self, palette};
use crate::treemap::squarify;

/// The treemap is 16:10, as in the mockup.
const TREEMAP_RATIO: f32 = 1.6;
/// Tiles beyond this many are too small to see.
const MAX_TILES: usize = 300;

impl DcleanApp {
    /// Focuses `node` (a folder of the scan tree) and computes its rows and tiles.
    pub fn explorer_open(&mut self, node: u32) {
        let ex = &mut self.explorer;
        ex.rows.clear();
        let Some(tree) = &self.tree else {
            ex.shown.clear();
            ex.tiles.clear();
            return;
        };
        let node = match tree.nodes.get(node as usize) {
            Some(n) if n.is_dir => node,
            _ => 0,
        };
        let arts = &self.art_nodes;
        ex.rows = tree
            .children(node)
            .map(|c| {
                let n = &tree.nodes[c as usize];
                let lo = arts.partition_point(|a| a.0 < c);
                let hi = arts.partition_point(|a| a.0 <= c + n.descendants);
                let inside = &arts[lo..hi];
                ExplorerRow {
                    node: c,
                    name: n.name.to_string().into(),
                    size: n.size,
                    clean: inside.iter().map(|a| a.1).sum(),
                    eco: inside.iter().max_by_key(|a| a.1).map(|a| a.2),
                    is_dir: n.is_dir,
                }
            })
            .collect();
        ex.rows.sort_by_key(|r| Reverse(r.size));
        if ex.focus != node {
            ex.current = None;
        }
        ex.focus = node;
        self.explorer_refilter();
    }

    fn explorer_refilter(&mut self) {
        let ex = &mut self.explorer;
        ex.shown = (0..ex.rows.len())
            .filter(|&i| !ex.artifacts_only || ex.rows[i].clean > 0)
            .collect();
        let sizes: Vec<u64> = ex
            .shown
            .iter()
            .take(MAX_TILES)
            .map(|&i| ex.rows[i].size)
            .collect();
        ex.tiles = squarify(&sizes, TREEMAP_RATIO);
        if ex.current.is_none_or(|c| !ex.shown.contains(&c)) {
            ex.current = ex.shown.first().copied();
        }
    }

    /// Clicks on a row or tile: the first click selects, a second click or a double click opens.
    fn explorer_click(&mut self, row: usize, clicks: usize) {
        let ex = &mut self.explorer;
        if (ex.current == Some(row) || clicks > 1) && ex.rows[row].is_dir {
            let node = ex.rows[row].node;
            self.explorer_open(node);
        } else {
            ex.current = Some(row);
        }
    }

    fn explorer_up(&mut self) {
        let Some(tree) = &self.tree else { return };
        let focus = self.explorer.focus;
        if focus != 0 {
            let parent = tree.nodes[focus as usize].parent;
            self.explorer_open(parent);
            self.explorer.current = self.explorer.rows.iter().position(|r| r.node == focus);
        }
    }

    fn explorer_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let ex = &mut self.explorer;
        let pos = ex
            .current
            .and_then(|c| ex.shown.iter().position(|&s| s == c))
            .unwrap_or(0);
        match event.keystroke.key.as_str() {
            "down" | "up" if !ex.shown.is_empty() => {
                let next = if event.keystroke.key == "down" {
                    (pos + 1).min(ex.shown.len() - 1)
                } else {
                    pos.saturating_sub(1)
                };
                ex.current = Some(ex.shown[next]);
                ex.scroll.scroll_to_item(next, ScrollStrategy::Center);
            }
            "enter" => {
                if let Some(row) = ex.current {
                    self.explorer_click(row, 2);
                }
            }
            "backspace" => self.explorer_up(),
            "d" => {
                // Opens the selected artifact in the Cleanup inspector, where Trash is one click.
                let node = ex.current.map(|r| ex.rows[r].node);
                if let Some(ix) = self
                    .items
                    .iter()
                    .position(|i| i.node.is_some() && i.node == node)
                {
                    self.current = Some(ix);
                    self.tab = Tab::Cleanup;
                }
            }
            _ => return,
        }
        cx.notify();
    }

    pub fn render_explorer(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        if self.tree.is_none() {
            return v_flex().size_full().p_6().child(
                div()
                    .text_color(p.muted)
                    .child("The explorer opens when the scan ends."),
            );
        }
        v_flex()
            .size_full()
            .p_6()
            .gap_4()
            .child(self.render_explorer_toolbar(cx))
            .child(
                h_flex()
                    .items_start()
                    .flex_1()
                    .min_h_0()
                    .gap_4()
                    .child(self.render_treemap(cx))
                    .child(self.render_explorer_list(cx)),
            )
    }

    fn render_explorer_toolbar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let mut crumbs = Vec::new();
        if let Some(tree) = &self.tree {
            let mut n = self.explorer.focus;
            loop {
                let label: SharedString = if n == 0 {
                    tilde(&tree.root).into()
                } else {
                    tree.nodes[n as usize].name.to_string().into()
                };
                crumbs.push((n, label));
                if n == 0 {
                    break;
                }
                n = tree.nodes[n as usize].parent;
            }
        }
        crumbs.reverse();
        let last = crumbs.len().saturating_sub(1);
        let crumbs = crumbs
            .into_iter()
            .enumerate()
            .flat_map(|(i, (node, label))| {
                let crumb = if i == last {
                    measured(label).px_2().into_any_element()
                } else {
                    Button::new(("crumb", node as usize))
                        .ghost()
                        .small()
                        .child(measured(label).text_color(p.muted))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.explorer_open(node);
                            cx.notify();
                        }))
                        .into_any_element()
                };
                let sep = (i > 0).then(|| {
                    Icon::new(IconName::ChevronRight)
                        .xsmall()
                        .text_color(p.muted)
                        .into_any_element()
                });
                sep.into_iter().chain(Some(crumb))
            });
        h_flex()
            .flex_wrap()
            .gap_3()
            .child(h_flex().gap_1().min_w_0().children(crumbs))
            .child(div().flex_1())
            .child(
                Checkbox::new("artifacts-only")
                    .label("Only folders with artifacts")
                    .checked(self.explorer.artifacts_only)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.explorer.artifacts_only = *checked;
                        this.explorer_refilter();
                        cx.notify();
                    })),
            )
            .child(segmented(
                "color-by",
                &[(false, "Cleanable share"), (true, "Ecosystem")],
                self.explorer.color_by_eco,
                cx,
                |this, eco| this.explorer.color_by_eco = eco,
            ))
    }

    fn tile_color(&self, row: &ExplorerRow) -> Hsla {
        if self.explorer.color_by_eco {
            row.eco
                .map(|r| theme::eco_color(&self.rules[r].ecosystem))
                .unwrap_or(palette().mark_other)
        } else {
            theme::cleanable_share(share(row.clean, row.size))
        }
    }

    fn render_treemap(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let ex = &self.explorer;
        let tiles = ex.tiles.iter().map(|t| {
            let row_ix = ex.shown[t.ix];
            let row = &ex.rows[row_ix];
            let current = ex.current == Some(row_ix);
            let label = t.w > 0.094 && t.h > 0.067;
            div()
                .id(("tile", row.node as usize))
                .absolute()
                .left(relative(t.x))
                .top(relative(t.y))
                .w(relative(t.w))
                .h(relative(t.h))
                .p_px()
                .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                    this.explorer_click(row_ix, e.click_count());
                    cx.notify();
                }))
                .child(
                    v_flex()
                        .size_full()
                        .overflow_hidden()
                        .rounded_sm()
                        .px_2()
                        .py_1()
                        .bg(self.tile_color(row))
                        .border_1()
                        .border_color(if current { p.ink } else { p.paper_2 })
                        .hover(|this| this.opacity(0.85))
                        .text_color(p.paper_3)
                        .text_xs()
                        .when(label, |this| {
                            this.child(div().truncate().child(row.name.clone()))
                                .child(measured(format_size(row.size)).truncate())
                        }),
                )
        });
        let key = if ex.color_by_eco {
            h_flex()
                .flex_wrap()
                .gap_3()
                .children(theme::ECOSYSTEMS.iter().map(|(id, name, _)| {
                    h_flex()
                        .gap_2()
                        .child(swatch(theme::eco_color(id)))
                        .child(*name)
                }))
                .child(
                    h_flex()
                        .gap_2()
                        .child(swatch(p.mark_other))
                        .child("No artifacts"),
                )
        } else {
            h_flex()
                .gap_3()
                .child("Nothing to clean")
                .child(div().w(rems(8.75)).h_2().rounded_xs().bg(linear_gradient(
                    90.,
                    linear_color_stop(p.mark_other, 0.),
                    linear_color_stop(p.accent, 1.),
                )))
                .child("All of it can be cleaned")
        };
        panel()
            .flex_grow(1.5)
            .flex_basis(relative(0.))
            .p_3()
            .child(
                div()
                    .relative()
                    .w_full()
                    .aspect_ratio(TREEMAP_RATIO)
                    .children(tiles)
                    .when(ex.tiles.is_empty(), |this| {
                        this.child(
                            div()
                                .p_4()
                                .text_color(p.muted)
                                .child("This folder is empty."),
                        )
                    }),
            )
            .child(key.mt_3().text_xs().text_color(p.muted))
    }

    fn render_explorer_list(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let header = h_flex()
            .flex_none()
            .px_4()
            .py_2()
            .gap_3()
            .text_xs()
            .text_color(p.muted)
            .border_b_1()
            .border_color(p.rule)
            .child(div().flex_1().child("Name"))
            .child(div().w(rems(5.5)).text_right().child("Size"))
            .child(div().w(rems(6.)).child("Share"))
            .child(div().w(rems(5.5)).text_right().child("Cleanable"));
        let keys = h_flex()
            .flex_none()
            .flex_wrap()
            .gap_1()
            .px_4()
            .py_3()
            .border_t_1()
            .border_color(p.rule)
            .text_xs()
            .text_color(p.muted)
            .child(Kbd::label("Up"))
            .child(Kbd::label("Down"))
            .child("move,")
            .child(Kbd::label("Enter"))
            .child("open,")
            .child(Kbd::label("Backspace"))
            .child("up a level,")
            .child(Kbd::label("D"))
            .child("review the selected artifact");
        v_flex()
            .id("explorer-list")
            .track_focus(&self.explorer.focus_handle)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| this.explorer_key(e, cx)))
            .flex_1()
            .flex_basis(relative(0.))
            .min_w_0()
            .h_full()
            .rounded_lg()
            .bg(p.paper_2)
            .border_1()
            .border_color(p.rule)
            .overflow_hidden()
            .child(header)
            .child(
                uniform_list(
                    "explorer-rows",
                    self.explorer.shown.len(),
                    cx.processor(|this, range: Range<usize>, _, cx| {
                        this.render_explorer_rows(range, cx)
                    }),
                )
                .track_scroll(&self.explorer.scroll)
                .flex_1(),
            )
            .child(keys)
    }

    fn render_explorer_rows(
        &mut self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let p = palette();
        let ex = &self.explorer;
        let max = ex.shown.first().map_or(1, |&i| ex.rows[i].size.max(1));
        range
            .filter_map(|pos| ex.shown.get(pos).copied())
            .map(|row_ix| {
                let row = &ex.rows[row_ix];
                let current = ex.current == Some(row_ix);
                h_flex()
                    .id(("row", row.node as usize))
                    .px_4()
                    .py_1()
                    .gap_3()
                    .border_b_1()
                    .border_color(p.rule)
                    .when(current, |this| this.bg(p.cool_soft))
                    .hover(|this| this.bg(p.paper_3))
                    .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                        this.explorer.focus_handle.focus(window, cx);
                        this.explorer_click(row_ix, e.click_count());
                        cx.notify();
                    }))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_2()
                            .child(
                                Icon::new(if row.is_dir {
                                    IconName::Folder
                                } else {
                                    IconName::File
                                })
                                .xsmall()
                                .text_color(p.muted),
                            )
                            .child(div().truncate().child(row.name.clone())),
                    )
                    .child(measured(format_size(row.size)).w(rems(5.5)).text_right())
                    .child(
                        div().w(rems(6.)).child(
                            div()
                                .h_2()
                                .min_w_px()
                                .rounded_xs()
                                .bg(p.cool)
                                .w(relative(share(row.size, max))),
                        ),
                    )
                    .child(div().w(rems(5.5)).text_right().child(if row.clean > 0 {
                        measured(format_size(row.clean)).into_any_element()
                    } else {
                        div().text_color(p.muted).child("none").into_any_element()
                    }))
                    .into_any_element()
            })
            .collect()
    }
}
