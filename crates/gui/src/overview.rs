//! The Overview tab: what can be recovered, the disk, safety and ecosystem breakdowns,
//! and the largest items.

use dclean_core::ipc::Tab;
use dclean_core::{Safety, format_size};
use gpui_kit::component::{
    Sizable,
    button::{Button, ButtonVariants},
    h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{
    DcleanApp, EcoScope, Item, measured, panel, panel_head, path_label, percent, safety_chip,
    segmented, share, swatch,
};
use crate::theme::{self, palette};

impl DcleanApp {
    pub fn render_overview(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("overview")
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .child(
                h_flex()
                    .items_stretch()
                    .gap_4()
                    .child(self.render_summary(cx))
                    .child(self.render_disk())
                    .child(self.render_by_safety(cx)),
            )
            .child(self.render_by_ecosystem(cx))
            .child(self.render_largest(cx))
    }

    fn render_summary(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let (art, cache) = self.totals();
        let total = format_size(art + cache);
        let (number, unit) = total.split_once(' ').unwrap_or((&total, ""));
        let caches = match &self.caches {
            Some(_) => format!("{} in tool caches", format_size(cache)),
            None => "tool caches that are still being measured".into(),
        };
        panel()
            .flex_grow(1.25)
            .flex_basis(relative(0.))
            .min_w_0()
            .gap_4()
            .child(div().text_lg().text_color(p.ink_2).child("You can get back"))
            .child(
                h_flex()
                    .items_baseline()
                    .gap_2()
                    .font_family(crate::app::mono())
                    .child(div().text_size(rems(4.)).line_height(rems(4.)).child(number.to_string()))
                    .child(div().text_size(rems(1.6)).text_color(p.muted).child(unit.to_string())),
            )
            .child(div().text_color(p.ink_2).child(format!(
                "{} of build artifacts in {} project folders, and {caches}. Every item names the rule that found it and how it comes back.",
                format_size(art),
                self.items.len()
            )))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("review-cleanup")
                            .primary()
                            .label("Review cleanup")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.tab = Tab::Cleanup;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("open-caches")
                            .label("Tool caches")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.tab = Tab::Caches;
                                cx.notify();
                            })),
                    ),
            )
    }

    fn render_disk(&self) -> impl IntoElement {
        let p = palette();
        let (art, cache) = self.totals();
        let panel = panel().flex_1();
        let Some(disk) = &self.disk else {
            return panel.child(panel_head("Disk", div())).child(
                div()
                    .text_color(p.muted)
                    .child("The volume size is not known yet."),
            );
        };
        let other = disk.used.saturating_sub(art + cache);
        let parts = [
            ("Build artifacts", art, p.accent),
            ("Tool caches", cache, p.cool),
            ("Other used", other, p.mark_other),
            ("Free", disk.free, p.mark_free),
        ];
        let whole: u64 = parts.iter().map(|(_, v, _)| v).sum();
        panel
            .child(panel_head(
                "Disk",
                div().text_color(p.muted).child(format!(
                    "{}, {}",
                    disk.mount,
                    format_size(disk.total)
                )),
            ))
            .child(stack(parts.iter().map(|&(_, v, c)| (share(v, whole), c))))
            .child(
                v_flex()
                    .mt_4()
                    .gap_2()
                    .children(parts.iter().map(|&(name, v, c)| {
                        legend_row(c, name, None, format_size(v), Some(percent(v, whole)))
                    })),
            )
    }

    fn render_by_safety(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut by = [0u64; 3];
        for item in self.items.iter().chain(self.caches.iter().flatten()) {
            by[item.cand.safety as usize] += item.cand.size;
        }
        let whole: u64 = by.iter().sum();
        let levels = [
            (Safety::Safe, "Safe", "comes back by itself"),
            (Safety::Caution, "Caution", "large download or local state"),
            (Safety::Dangerous, "Dangerous", "can lose data"),
        ];
        panel()
            .flex_1()
            .child(panel_head(
                "By safety",
                Button::new("levels")
                    .ghost()
                    .small()
                    .label("What the levels mean")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tab = Tab::Rules;
                        cx.notify();
                    })),
            ))
            .child(stack(levels.iter().map(|(s, _, _)| {
                (share(by[*s as usize], whole), theme::safety_color(*s))
            })))
            .child(
                v_flex()
                    .mt_4()
                    .gap_2()
                    .children(levels.iter().map(|&(s, name, note)| {
                        let v = by[s as usize];
                        legend_row(
                            theme::safety_color(s),
                            name,
                            Some(note),
                            if v > 0 { format_size(v) } else { "none".into() },
                            None,
                        )
                    })),
            )
    }

    fn render_by_ecosystem(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let scope = self.eco_scope;
        let mut totals: Vec<(String, u64, u64)> = Vec::new();
        let mut add = |item: &Item, cache: bool| {
            let eco = &self.rules[item.rule].ecosystem;
            let ix = match totals.iter().position(|(e, _, _)| e == eco) {
                Some(ix) => ix,
                None => {
                    totals.push((eco.clone(), 0, 0));
                    totals.len() - 1
                }
            };
            if cache {
                totals[ix].2 += item.cand.size;
            } else {
                totals[ix].1 += item.cand.size;
            }
        };
        if scope != EcoScope::Caches {
            self.items.iter().for_each(|i| add(i, false));
        }
        if scope != EcoScope::Projects {
            self.caches.iter().flatten().for_each(|i| add(i, true));
        }
        totals.retain(|(_, a, c)| a + c > 0);
        totals.sort_by_key(|(_, a, c)| std::cmp::Reverse(a + c));
        let max = totals.first().map_or(0, |(_, a, c)| a + c);
        let sum: u64 = totals.iter().map(|(_, a, c)| a + c).sum();

        panel()
            .child(panel_head(
                "By ecosystem",
                segmented(
                    "eco-scope",
                    &[
                        (EcoScope::All, "All"),
                        (EcoScope::Projects, "Projects"),
                        (EcoScope::Caches, "Tool caches"),
                    ],
                    scope,
                    cx,
                    |this, s| this.eco_scope = s,
                ),
            ))
            .child(
                v_flex()
                    .gap_2()
                    .children(totals.iter().map(|(eco, art, cache)| {
                        let color = theme::eco_color(eco);
                        h_flex()
                            .gap_3()
                            .child(
                                h_flex()
                                    .w(rems(9.))
                                    .gap_2()
                                    .child(swatch(color))
                                    .child(theme::eco_name(eco).to_string()),
                            )
                            .child(
                                h_flex()
                                    .flex_1()
                                    .h_5()
                                    .gap_px()
                                    .bg(p.paper_3)
                                    .when(*art > 0, |this| {
                                        this.child(
                                            div().h_full().w(relative(share(*art, max))).bg(color),
                                        )
                                    })
                                    .when(*cache > 0, |this| {
                                        this.child(
                                            div()
                                                .h_full()
                                                .w(relative(share(*cache, max)))
                                                .bg(color.opacity(0.5)),
                                        )
                                    }),
                            )
                            .child(measured(format_size(art + cache)).w(rems(6.5)).text_right())
                            .child(
                                div()
                                    .w(rems(5.))
                                    .text_right()
                                    .text_xs()
                                    .text_color(p.muted)
                                    .child(percent(art + cache, sum)),
                            )
                    })),
            )
            .when(totals.is_empty(), |this| {
                this.child(div().text_color(p.muted).child("Nothing found yet."))
            })
            .when(scope == EcoScope::All && !totals.is_empty(), |this| {
                this.child(
                    h_flex()
                        .mt_3()
                        .gap_4()
                        .text_xs()
                        .text_color(p.muted)
                        .child(
                            h_flex()
                                .gap_2()
                                .child(div().w_3p5().h_2().bg(p.ink_2))
                                .child("In projects"),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .child(div().w_3p5().h_2().bg(p.ink_2.opacity(0.45)))
                                .child("In tool caches"),
                        ),
                )
            })
    }

    fn render_largest(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let mut all: Vec<(&Item, bool)> = self
            .items
            .iter()
            .map(|i| (i, false))
            .chain(self.caches.iter().flatten().map(|i| (i, true)))
            .collect();
        all.sort_by_key(|(i, _)| std::cmp::Reverse(i.cand.size));
        all.truncate(6);
        let rows = all.into_iter().map(|(item, cache)| {
            let rule = &self.rules[item.rule];
            let path = item.cand.path.clone();
            h_flex()
                .gap_3()
                .py_2()
                .border_t_1()
                .border_color(p.rule)
                .child(measured(item.size.clone()).w(rems(6.)).text_right())
                .child(
                    h_flex()
                        .w(rems(12.))
                        .gap_2()
                        .child(swatch(theme::eco_color(&rule.ecosystem)))
                        .child(div().truncate().child(rule.name.clone())),
                )
                .child(div().w(rems(6.5)).child(safety_chip(item.cand.safety)))
                .child(div().flex_1().min_w_0().child(path_label(&item.path)))
                .child(
                    Button::new(SharedString::from(format!("review:{}", item.path)))
                        .small()
                        .label("Review")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if cache {
                                this.tab = Tab::Caches;
                            } else {
                                this.tab = Tab::Cleanup;
                                this.current = this.items.iter().position(|i| i.cand.path == path);
                            }
                            cx.notify();
                        })),
                )
        });
        panel()
            .child(panel_head(
                "Largest items",
                Button::new("all-items")
                    .ghost()
                    .small()
                    .label(format!("All {}", self.items.len()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tab = Tab::Cleanup;
                        cx.notify();
                    })),
            ))
            .child(
                h_flex()
                    .gap_3()
                    .pb_2()
                    .text_xs()
                    .text_color(p.muted)
                    .child(div().w(rems(6.)).text_right().child("Size"))
                    .child(div().w(rems(12.)).child("Rule"))
                    .child(div().w(rems(6.5)).child("Safety"))
                    .child(div().flex_1().child("Path")),
            )
            .children(rows)
    }
}

/// A stacked bar: one segment per (share, colour).
fn stack(parts: impl Iterator<Item = (f32, Hsla)>) -> Div {
    h_flex()
        .h_7()
        .gap_0p5()
        .rounded_sm()
        .overflow_hidden()
        .bg(palette().paper_3)
        .children(
            parts
                .filter(|(s, _)| *s > 0.0)
                .map(|(s, c)| div().h_full().min_w_0p5().w(relative(s)).bg(c)),
        )
}

fn legend_row(
    color: Hsla,
    name: &'static str,
    note: Option<&'static str>,
    value: String,
    pct: Option<String>,
) -> Div {
    let p = palette();
    h_flex()
        .gap_2()
        .text_color(p.ink_2)
        .child(swatch(color))
        .child(name)
        .when_some(note, |this, note| {
            this.child(div().text_color(p.muted).child(note))
        })
        .child(div().flex_1())
        .child(measured(value).text_color(p.ink))
        .when_some(pct, |this, pct| {
            this.child(measured(pct).w(rems(2.5)).text_right().text_color(p.muted))
        })
}
