//! The Cleanup tab: filters, the virtualized list of artifacts, the inspector that
//! explains the rule, the selection bar, and the permanent-delete confirmation.

use std::ops::Range;

use dclean_core::{Method, Safety, format_size};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{
    ActiveTheme, Disableable, Icon, IconName, Sizable, WindowExt,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    checkbox::Checkbox,
    h_flex,
    input::Input,
    select::Select,
    skeleton::Skeleton,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{
    DcleanApp, ScanState, measured, mono, panel, path_label, safety_chip, share, swatch, tilde,
};
use crate::theme::{self, palette};

const SAFETY: [(Safety, &str); 3] = [
    (Safety::Safe, "Safe"),
    (Safety::Caution, "Caution"),
    (Safety::Dangerous, "Dangerous"),
];

impl DcleanApp {
    pub fn render_cleanup(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let _ = window;
        v_flex()
            .size_full()
            .p_6()
            .gap_4()
            .child(self.render_cleanup_toolbar(cx))
            .child(
                h_flex()
                    .items_start()
                    .flex_1()
                    .min_h_0()
                    .gap_4()
                    .child(self.render_cleanup_table(cx))
                    .child(self.render_inspector(cx)),
            )
            .when(self.selection().0 > 0, |this| {
                this.child(self.render_selection_bar(cx))
            })
    }

    fn render_cleanup_toolbar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let mut counts = [0usize; 3];
        for item in &self.items {
            counts[item.cand.safety as usize] += 1;
        }
        let chips = SAFETY.iter().map(|&(safety, label)| {
            let on = self.filter.safety[safety as usize];
            let style = ButtonCustomVariant::new(cx)
                .color(if on {
                    theme::safety_soft(safety)
                } else {
                    p.paper_2
                })
                .foreground(if on { p.ink } else { p.muted })
                .hover(if on {
                    theme::safety_soft(safety)
                } else {
                    p.paper_3
                })
                .active(p.paper_3)
                .shadow(false);
            Button::new(("safety", safety as usize))
                .custom(style)
                .border_1()
                .border_color(if on { p.rule_2 } else { p.rule })
                .child(div().size_2().rounded_xs().bg(theme::safety_color(safety)))
                .child(label)
                .child(measured(counts[safety as usize].to_string()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let ix = safety as usize;
                    this.filter.safety[ix] = !this.filter.safety[ix];
                    this.refilter();
                    cx.notify();
                }))
        });
        h_flex()
            .flex_wrap()
            .gap_3()
            .child(
                Input::new(&self.query)
                    .prefix(Icon::new(IconName::Search).text_color(p.muted))
                    .w(rems(18.)),
            )
            .child(h_flex().gap_2().children(chips))
            .child(Select::new(&self.eco_select).w(rems(11.)))
            .child(Select::new(&self.min_select).w(rems(11.)))
    }

    fn render_cleanup_table(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let container = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .rounded_lg()
            .bg(p.paper_2)
            .border_1()
            .border_color(p.rule)
            .overflow_hidden();

        let state: Option<AnyElement> = match &self.scan_state {
            ScanState::Scanning if self.items.is_empty() => Some(
                v_flex()
                    .gap_3()
                    .p_6()
                    .child(
                        div()
                            .text_color(p.muted)
                            .child("Scanning. Results appear when the scan ends."),
                    )
                    .children((0..5).map(|_| Skeleton::new().w_full().h_9().rounded_md()))
                    .into_any_element(),
            ),
            ScanState::Failed(e) => Some(
                v_flex()
                    .items_start()
                    .gap_3()
                    .p_8()
                    .child(Icon::new(IconName::TriangleAlert).large().text_color(p.bad))
                    .child(div().text_lg().child("The scan stopped"))
                    .child(div().text_color(p.muted).child(format!("dclean could not scan {e}.")))
                    .child(
                        Button::new("scan-again")
                            .label("Scan again")
                            .on_click(cx.listener(|this, _, _, cx| this.rescan(None, cx))),
                    )
                    .into_any_element(),
            ),
            _ if self.items.is_empty() => Some(
                v_flex()
                    .items_start()
                    .gap_3()
                    .p_8()
                    .child(div().text_lg().child("No build artifacts found"))
                    .child(div().text_color(p.muted).child(format!(
                        "No rule matches a folder in {}. Check the tool caches, or scan another folder.",
                        tilde(&self.root)
                    )))
                    .into_any_element(),
            ),
            _ if self.shown.is_empty() => Some(
                v_flex()
                    .items_start()
                    .gap_3()
                    .p_8()
                    .child(div().text_lg().child("Nothing matches these filters"))
                    .child(
                        div()
                            .text_color(p.muted)
                            .child("The safety, ecosystem, or size filters hide every item."),
                    )
                    .child(
                        Button::new("clear-filters")
                            .label("Clear filters")
                            .on_click(cx.listener(|this, _, window, cx| this.clear_filters(window, cx))),
                    )
                    .into_any_element(),
            ),
            _ => None,
        };
        if let Some(state) = state {
            return container.child(state);
        }

        let all = self.shown.iter().all(|&ix| self.selected[ix]);
        let some = self.shown.iter().any(|&ix| self.selected[ix]);
        let header = h_flex()
            .flex_none()
            .px_4()
            .py_2()
            .gap_3()
            .text_xs()
            .text_color(p.muted)
            .border_b_1()
            .border_color(p.rule)
            .child(
                div().w_6().child(
                    Checkbox::new("select-all")
                        .checked(all)
                        .indeterminate(some && !all)
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            for &ix in &this.shown {
                                this.selected[ix] = *checked;
                            }
                            cx.notify();
                        })),
                ),
            )
            .child(div().w(rems(6.)).text_right().child("Size"))
            .child(div().w(rems(12.)).child("Rule"))
            .child(div().w(rems(6.5)).child("Safety"))
            .child(div().flex_1().child("Path"));
        container.child(header).child(
            uniform_list(
                "cleanup-rows",
                self.shown.len(),
                cx.processor(|this, range: Range<usize>, _, cx| {
                    this.render_cleanup_rows(range, cx)
                }),
            )
            .track_scroll(&self.cleanup_scroll)
            .flex_1(),
        )
    }

    fn render_cleanup_rows(
        &mut self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let p = palette();
        let max = self.items.iter().map(|i| i.cand.size).max().unwrap_or(1);
        range
            .filter_map(|row| self.shown.get(row).copied())
            .map(|ix| {
                let item = &self.items[ix];
                let rule = &self.rules[item.rule];
                let selected = self.selected[ix];
                let current = self.current == Some(ix);
                let eco = theme::eco_color(&rule.ecosystem);
                let proof = if rule.markers.is_empty() {
                    "tool cache".to_string()
                } else {
                    format!("next to {}", rule.markers.join(" or "))
                };
                h_flex()
                    .id(item.path.clone())
                    .h(rems(3.25))
                    .px_4()
                    .gap_3()
                    .border_b_1()
                    .border_color(if current { p.cool } else { p.rule })
                    .when(current, |this| this.border_1())
                    .when(selected, |this| this.bg(p.cool_soft))
                    .hover(|this| this.bg(p.paper_3))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.current = Some(ix);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w_6()
                            .child(Checkbox::new("sel").checked(selected).on_click(cx.listener(
                                move |this, checked: &bool, _, cx| {
                                    this.selected[ix] = *checked;
                                    cx.notify();
                                },
                            ))),
                    )
                    .child(
                        v_flex()
                            .w(rems(6.))
                            .items_end()
                            .gap_1()
                            .child(measured(item.size.clone()))
                            .child(
                                div().w(rems(4.5)).h_1().rounded_sm().bg(p.rule).child(
                                    div()
                                        .h_full()
                                        .rounded_sm()
                                        .bg(eco)
                                        .w(relative(share(item.cand.size, max).max(0.02))),
                                ),
                            ),
                    )
                    .child(
                        v_flex()
                            .w(rems(12.))
                            .min_w_0()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(swatch(eco))
                                    .child(div().truncate().child(rule.name.clone())),
                            )
                            .child(div().text_xs().text_color(p.muted).truncate().child(proof)),
                    )
                    .child(div().w(rems(6.5)).child(safety_chip(item.cand.safety)))
                    .child(div().flex_1().min_w_0().child(path_label(&item.path)))
                    .into_any_element()
            })
            .collect()
    }

    fn render_inspector(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let inspector = panel().w(rems(22.)).flex_none().gap_4();
        let Some(ix) = self.current.filter(|&c| c < self.items.len()) else {
            return inspector.child(
                div()
                    .text_color(p.muted)
                    .child("Select an item to see why it can be cleaned."),
            );
        };
        let item = &self.items[ix];
        let rule = &self.rules[item.rule];
        let dir = item.dir().to_string();
        let project = item.project().to_string();
        let kind = match dir.as_str() {
            "node_modules" | "Pods" | "vendor" | ".venv" | "venv" | "__pypackages__" => {
                "installed dependencies"
            }
            "target" | "build" | "dist" | "out" | ".next" | ".nuxt" | "DerivedData" => {
                "build output"
            }
            _ => "cache",
        };
        let proof_line = if rule.markers.is_empty() {
            h_flex()
                .gap_2()
                .child(swatch(theme::eco_color(&rule.ecosystem)))
                .child(
                    div()
                        .text_color(p.muted)
                        .child("A tool cache outside your projects"),
                )
        } else {
            h_flex()
                .flex_wrap()
                .gap_2()
                .child(swatch(theme::eco_color(&rule.ecosystem)))
                .child(measured(format!("{dir}/")))
                .child(div().text_color(p.muted).child("is next to"))
                .child(measured(rule.markers.join(" or ")))
        };
        let fact = |label: &'static str, value: AnyElement| {
            v_flex()
                .gap_0p5()
                .child(div().text_xs().text_color(p.muted).child(label))
                .child(div().text_color(p.ink_2).child(value))
        };
        let cand = item.cand.clone();
        let busy = self.busy;
        let clean_cmd = rule.clean_cmd.clone();
        let project_path = item.cand.path.parent().map(|p| p.to_path_buf());
        let artifact_path = item.cand.path.clone();

        inspector
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .font_family(mono())
                            .text_2xl()
                            .line_height(rems(1.6))
                            .child(item.size.clone()),
                    )
                    .child(
                        div()
                            .font_family(mono())
                            .text_color(p.ink)
                            .child(item.path.clone()),
                    ),
            )
            .child(
                div()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .bg(p.paper_3)
                    .border_1()
                    .border_color(p.rule)
                    .child(proof_line),
            )
            .child(
                v_flex()
                    .gap_3()
                    .child(fact(
                        "What it is",
                        if rule.markers.is_empty() {
                            format!("The {} cache.", rule.name).into_any_element()
                        } else {
                            format!("{} {kind} of the project {project}.", rule.name)
                                .into_any_element()
                        },
                    ))
                    .child(fact(
                        "Safety",
                        safety_chip(item.cand.safety).into_any_element(),
                    ))
                    .child(fact(
                        "How it comes back",
                        rule.restore.clone().into_any_element(),
                    ))
                    .when_some(clean_cmd.clone(), |this, cmd| {
                        let copy = cmd.clone();
                        this.child(fact(
                            "Official clean command",
                            h_flex()
                                .justify_between()
                                .pl_3()
                                .rounded_md()
                                .bg(p.paper_3)
                                .border_1()
                                .border_color(p.rule)
                                .font_family(mono())
                                .text_color(p.cool)
                                .child(cmd)
                                .child(
                                    Button::new("copy-cmd")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Copy)
                                        .tooltip("Copy command")
                                        .on_click(move |_, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                copy.clone(),
                                            ))
                                        }),
                                )
                                .into_any_element(),
                        ))
                    }),
            )
            .child(div().h_px().bg(p.rule))
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        Button::new("trash-one")
                            .w_full()
                            .icon(Lucide::Trash)
                            .label("Move to Trash")
                            .disabled(busy)
                            .on_click(cx.listener({
                                let cand = cand.clone();
                                move |this, _, window, cx| {
                                    this.start_clean(vec![cand.clone()], Method::Trash, window, cx)
                                }
                            })),
                    )
                    .when_some(clean_cmd, |this, cmd| {
                        this.child(
                            Button::new("run-cmd")
                                .w_full()
                                .icon(Lucide::Terminal)
                                .label(format!("Run {cmd}"))
                                .disabled(busy)
                                .on_click(cx.listener({
                                    let cand = cand.clone();
                                    move |this, _, window, cx| {
                                        this.run_command(cand.clone(), window, cx)
                                    }
                                })),
                        )
                    })
                    .child(
                        Button::new("ignore")
                            .ghost()
                            .w_full()
                            .icon(IconName::EyeOff)
                            .label("Ignore this folder")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.exclude(&artifact_path, false, window, cx)
                            })),
                    )
                    .when_some(
                        project_path.filter(|_| !project.is_empty()),
                        |this, path| {
                            this.child(
                                Button::new("protect")
                                    .ghost()
                                    .w_full()
                                    .icon(Lucide::Shield)
                                    .label(format!("Protect {project}"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.exclude(&path, true, window, cx)
                                    })),
                            )
                        },
                    ),
            )
            .when_some(self.render_console(), |this, console| this.child(console))
    }

    /// The output of the last official clean command.
    pub fn render_console(&self) -> Option<AnyElement> {
        let p = palette();
        let console = self.console.as_ref()?;
        let status = match console.status {
            None => div().text_color(p.muted).child("Running…"),
            Some(true) => div()
                .text_color(p.ok)
                .child("exit 0. dclean measured the folder again."),
            Some(false) => div().text_color(p.bad).child("The command failed."),
        };
        Some(
            v_flex()
                .id("console")
                .max_h(rems(14.))
                .overflow_y_scroll()
                .p_4()
                .gap_1()
                .rounded_lg()
                .bg(p.paper_3)
                .border_1()
                .border_color(p.rule)
                .font_family(mono())
                .text_xs()
                .text_color(p.ink_2)
                .child(div().text_color(p.cool).child(format!("$ {}", console.cmd)))
                .when(!console.output.is_empty(), |this| {
                    this.child(console.output.clone())
                })
                .child(status)
                .into_any_element(),
        )
    }

    fn render_selection_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let (n, bytes) = self.selection();
        let danger_quiet = ButtonCustomVariant::new(cx)
            .color(cx.theme().transparent)
            .foreground(p.bad)
            .hover(p.bad_soft)
            .active(p.bad_soft)
            .shadow(false);
        h_flex()
            .flex_none()
            .justify_between()
            .gap_4()
            .py_3()
            .pl_4()
            .pr_3()
            .rounded_lg()
            .bg(p.paper_3)
            .border_1()
            .border_color(p.rule_2)
            .child(
                h_flex()
                    .gap_1()
                    .child(measured(n.to_string()))
                    .child("selected,")
                    .child(measured(format_size(bytes))),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("clear-selection")
                            .ghost()
                            .label("Clear")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.selected.iter_mut().for_each(|s| *s = false);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("delete")
                            .custom(danger_quiet)
                            .label("Delete permanently…")
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.confirm_delete(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("trash")
                            .primary()
                            .icon(Lucide::Trash)
                            .label("Move to Trash")
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let cands = this.selected_candidates();
                                this.start_clean(cands, Method::Trash, window, cx)
                            })),
                    ),
            )
    }

    fn selected_candidates(&self) -> Vec<dclean_core::Candidate> {
        self.items
            .iter()
            .zip(&self.selected)
            .filter(|(_, s)| **s)
            .map(|(i, _)| i.cand.clone())
            .collect()
    }

    /// The confirmation of the mockup: permanent deletion skips the Trash.
    fn confirm_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (n, bytes) = self.selection();
        if n == 0 {
            return;
        }
        let cands = self.selected_candidates();
        let app = cx.entity();
        window.open_dialog(cx, move |dialog, _, _| {
            let action = |method: Method| {
                let (app, cands) = (app.clone(), cands.clone());
                move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    window.close_dialog(cx);
                    app.update(cx, |app, cx| app.start_clean(cands.clone(), method, window, cx));
                }
            };
            dialog
                .title("Delete permanently?")
                .w(px(480.))
                .child(
                    div().text_color(palette().muted).child(format!(
                        "{n} folders, {}. They skip the Trash and you cannot undo this. Move to Trash keeps a way back.",
                        format_size(bytes)
                    )),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("cancel")
                                .label("Cancel")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("trash-instead")
                                .label("Move to Trash instead")
                                .on_click(action(Method::Trash)),
                        )
                        .child(
                            Button::new("delete-now")
                                .danger()
                                .label("Delete permanently")
                                .on_click(action(Method::Delete)),
                        ),
                )
        });
    }
}
