//! The History tab: the cleanups of this session, and the ignored and protected paths.

use dclean_core::format_size;
use dclean_core::ipc::Tab;
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{DcleanApp, measured, panel, panel_head};
use crate::theme::palette;

impl DcleanApp {
    pub fn render_history(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let done = if self.history.is_empty() {
            panel()
                .flex_grow(1.4)
                .flex_basis(relative(0.))
                .items_start()
                .gap_3()
                .child(div().text_lg().child("No cleanups yet"))
                .child(div().text_color(p.muted).child(
                    "Items you clean in this session appear here with the space they freed. Items in the Trash can be put back from the Trash.",
                ))
                .child(
                    Button::new("go-cleanup")
                        .primary()
                        .label("Go to cleanup")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.tab = Tab::Cleanup;
                            cx.notify();
                        })),
                )
        } else {
            let freed: u64 = self.history.iter().map(|h| h.freed).sum();
            panel()
                .flex_grow(1.4)
                .flex_basis(relative(0.))
                .child(panel_head(
                    "This session",
                    measured(format!("{} freed", format_size(freed))).text_color(p.muted),
                ))
                .children(self.history.iter().rev().map(|entry| {
                    h_flex()
                        .gap_3()
                        .py_2()
                        .border_t_1()
                        .border_color(p.rule)
                        .child(div().flex_1().child(entry.text.clone()))
                        .child(measured(format_size(entry.freed)).text_color(p.ink_2))
                }))
        };
        let excluded: Vec<(String, &str)> = self
            .config
            .protected
            .iter()
            .map(|p| (p.clone(), "Protected"))
            .chain(self.config.ignored.iter().map(|p| (p.clone(), "Ignored")))
            .collect();
        let excluded = panel()
            .flex_1()
            .flex_basis(relative(0.))
            .child(panel_head("Ignored and protected", div()))
            .map(|this| {
                if excluded.is_empty() {
                    this.child(div().text_color(p.muted).child(
                        "Nothing is ignored. Use Ignore on an item to stop dclean from proposing it, or Protect to keep a whole project out of every scan.",
                    ))
                } else {
                    this.children(excluded.into_iter().map(|(path, kind)| {
                        h_flex()
                            .gap_3()
                            .py_1()
                            .child(div().w(rems(5.5)).text_color(p.muted).child(kind))
                            .child(measured(path).text_xs())
                    }))
                }
            });
        v_flex()
            .id("history")
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .child(div().text_2xl().child("History"))
            .child(h_flex().items_start().gap_4().child(done).child(excluded))
    }
}
