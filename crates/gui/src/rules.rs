//! The Rules tab: a readonly list of every rule with its safety, matches, and clean command.

use dclean_core::{Safety, format_size};
use gpui_kit::component::{Disableable, h_flex, switch::Switch, v_flex};
use gpui_kit::*;

use crate::app::{DcleanApp, RuleKind, measured, panel, safety_chip, segmented, swatch};
use crate::theme::{self, palette};

impl DcleanApp {
    pub fn render_rules(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let head = v_flex()
            .gap_2()
            .max_w(rems(50.))
            .child(div().text_2xl().child("Rules"))
            .child(div().text_color(p.muted).child(
                "A rule says when a folder is a cache or a build artifact. A project rule needs a marker file beside the folder, so target counts only next to Cargo.toml.",
            ));
        let levels = [
            (
                Safety::Safe,
                "The tool creates it again by itself on the next build or install.",
            ),
            (
                Safety::Caution,
                "It comes back, but with a large download or some lost local state.",
            ),
            (
                Safety::Dangerous,
                "It can hold data that does not come back. Hidden from cleanup unless you show it.",
            ),
        ];
        let levels = h_flex()
            .items_stretch()
            .gap_px()
            .rounded_lg()
            .overflow_hidden()
            .bg(p.rule)
            .border_1()
            .border_color(p.rule)
            .children(levels.iter().map(|&(s, text)| {
                v_flex()
                    .flex_1()
                    .gap_2()
                    .p_4()
                    .bg(p.paper_2)
                    .child(div().child(safety_chip(s)))
                    .child(div().text_color(p.ink_2).child(text))
            }));

        let kind = self.rule_kind;
        let header = h_flex()
            .gap_3()
            .pb_2()
            .text_xs()
            .text_color(p.muted)
            .child(div().w_8())
            .child(div().w(rems(13.)).child("Rule"))
            .child(div().flex_1().child("Matches"))
            .child(div().w(rems(6.5)).child("Safety"))
            .child(div().w(rems(9.)).child("Clean with"))
            .child(div().w(rems(8.)).text_right().child("Found now"));
        let rows = self
            .all_rules
            .iter()
            .filter(|(r, _)| match kind {
                RuleKind::All => true,
                RuleKind::Project => r.is_project_rule(),
                RuleKind::Global => !r.is_project_rule(),
            })
            .map(|(rule, enabled)| {
                let found: Vec<u64> = self
                    .items
                    .iter()
                    .chain(self.caches.iter().flatten())
                    .filter(|i| i.cand.rule_id == rule.id)
                    .map(|i| i.cand.size)
                    .collect();
                let matches = if rule.is_project_rule() {
                    h_flex()
                        .flex_wrap()
                        .gap_1()
                        .child(measured(rule.dirs.join(", ")).text_color(p.ink_2))
                        .child(div().text_color(p.muted).child("next to"))
                        .child(measured(rule.markers.join(", ")).text_color(p.ink_2))
                } else {
                    h_flex().child(measured(rule.paths.join(", ")).text_color(p.ink_2))
                };
                h_flex()
                    .gap_3()
                    .py_2()
                    .border_t_1()
                    .border_color(p.rule)
                    .text_xs()
                    .child(
                        div().w_8().child(
                            Switch::new(SharedString::from(format!("rule:{}", rule.id)))
                                .checked(*enabled)
                                .disabled(true),
                        ),
                    )
                    .child(
                        h_flex()
                            .w(rems(13.))
                            .gap_2()
                            .text_sm()
                            .child(swatch(theme::eco_color(&rule.ecosystem)))
                            .child(rule.name.clone()),
                    )
                    .child(div().flex_1().min_w_0().child(matches))
                    .child(div().w(rems(6.5)).child(safety_chip(rule.safety)))
                    .child(div().w(rems(9.)).child(match &rule.clean_cmd {
                        Some(cmd) => measured(cmd.clone()).into_any_element(),
                        None => div().text_color(p.muted).child("Trash").into_any_element(),
                    }))
                    .child(div().w(rems(8.)).text_right().child(if found.is_empty() {
                        div().text_color(p.muted).child("none").into_any_element()
                    } else if rule.is_project_rule() {
                        measured(format!(
                            "{} dirs, {}",
                            found.len(),
                            format_size(found.iter().sum())
                        ))
                        .into_any_element()
                    } else {
                        measured(format_size(found.iter().sum())).into_any_element()
                    }))
            });

        v_flex()
            .id("rules")
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .child(head)
            .child(levels)
            .child(h_flex().child(segmented(
                "rule-kind",
                &[
                    (RuleKind::All, "All"),
                    (RuleKind::Project, "Project"),
                    (RuleKind::Global, "Tool cache"),
                ],
                kind,
                cx,
                |this, k| this.rule_kind = k,
            )))
            .child(panel().child(header).children(rows))
            .child(div().text_xs().text_color(p.muted).child(
                "Rules switched off in config.toml show here switched off. Add or override rules in rules.d next to config.toml. Project rules come from kondo (MIT). Tool cache paths are not yet checked against each tool’s documentation.",
            ))
    }
}
