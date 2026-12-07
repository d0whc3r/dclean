//! The Tool caches tab: global caches of package managers and build tools.

use dclean_core::Method;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{Disableable, Sizable, button::Button, h_flex, spinner::Spinner, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{DcleanApp, measured, panel, path_label, safety_chip, swatch};
use crate::theme::{self, palette};

impl DcleanApp {
    pub fn render_caches(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let head = v_flex()
            .gap_2()
            .max_w(rems(50.))
            .child(div().text_2xl().child("Tool caches"))
            .child(div().text_color(p.muted).child(
                "Global caches of package managers and build tools, outside your projects. When a tool has its own clean command, dclean runs it, because the tool knows what is still in use.",
            ));
        let header = h_flex()
            .gap_3()
            .pb_2()
            .text_xs()
            .text_color(p.muted)
            .child(div().w(rems(16.)).child("Cache"))
            .child(div().w(rems(5.5)).text_right().child("Size"))
            .child(div().w(rems(6.5)).child("Safety"))
            .child(div().flex_1().child("Path"))
            .child(div().w(rems(9.)).child("Clean with"))
            .child(div().w(rems(5.5)));
        let body = match &self.caches {
            None => h_flex()
                .gap_2()
                .py_4()
                .text_color(p.muted)
                .child(Spinner::new().small().color(p.cool))
                .child("Measuring the tool caches…")
                .into_any_element(),
            Some(caches) if caches.is_empty() => div()
                .py_4()
                .text_color(p.muted)
                .child("No tool cache of the enabled rules exists on this machine.")
                .into_any_element(),
            Some(caches) => v_flex()
                .children(caches.iter().map(|item| {
                    let rule = &self.rules[item.rule];
                    let cand = item.cand.clone();
                    let action = match &rule.clean_cmd {
                        Some(_) => Button::new(item.path.clone())
                            .small()
                            .icon(Lucide::Terminal)
                            .label("Run")
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.run_command(cand.clone(), window, cx)
                            })),
                        None => Button::new(item.path.clone())
                            .small()
                            .icon(Lucide::Trash)
                            .label("Trash")
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.start_clean(vec![cand.clone()], Method::Trash, window, cx)
                            })),
                    };
                    h_flex()
                        .gap_3()
                        .py_2()
                        .border_t_1()
                        .border_color(p.rule)
                        .child(
                            v_flex()
                                .w(rems(16.))
                                .min_w_0()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .child(swatch(theme::eco_color(&rule.ecosystem)))
                                        .child(div().truncate().child(rule.name.clone())),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.muted)
                                        .child(rule.restore.clone()),
                                ),
                        )
                        .child(measured(item.size.clone()).w(rems(5.5)).text_right())
                        .child(div().w(rems(6.5)).child(safety_chip(item.cand.safety)))
                        .child(div().flex_1().min_w_0().child(path_label(&item.path)))
                        .child(
                            div().w(rems(9.)).child(match &rule.clean_cmd {
                                Some(cmd) => measured(cmd.clone()).text_xs().into_any_element(),
                                None => div()
                                    .text_color(p.muted)
                                    .child("Move to Trash")
                                    .into_any_element(),
                            }),
                        )
                        .child(h_flex().w(rems(5.5)).justify_end().child(action))
                }))
                .into_any_element(),
        };
        v_flex()
            .id("caches")
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .child(head)
            .child(panel().child(header).child(body))
            .when_some(self.render_console(), |this, console| this.child(console))
    }
}
