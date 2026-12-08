//! The rows of the Overview tab that `j`, `k`, and Enter use: the growth alerts, the
//! ecosystems, and the recommendations.

use std::collections::BTreeMap;

use dclean_app::RecommendationKind;
use dclean_core::AlertScope;

use crate::model::{Effect, Model, Tab};

/// The filter text that keeps the candidates of one ecosystem, for example `eco:js`.
pub const ECO_FILTER: &str = "eco:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverviewRow {
    /// An index into the growth alerts.
    Alert(usize),
    /// The reclaimable bytes of an ecosystem in projects and in tool caches.
    Ecosystem {
        key: String,
        artifacts: u64,
        caches: u64,
    },
    /// An index into the recommendations of the analysis.
    Advice(usize),
}

impl Model {
    /// The alerts, the ecosystems, largest first, then the recommendations.
    pub fn overview_rows(&self) -> Vec<OverviewRow> {
        let mut totals: BTreeMap<&str, (u64, u64)> = BTreeMap::new();
        for c in &self.candidates {
            totals.entry(&c.ecosystem).or_default().0 += c.size;
        }
        for c in self.caches.as_deref().unwrap_or_default() {
            totals.entry(&c.ecosystem).or_default().1 += c.size;
        }
        let mut ecosystems: Vec<(&str, u64, u64)> = totals
            .into_iter()
            .filter(|(_, (a, c))| a + c > 0)
            .map(|(key, (a, c))| (key, a, c))
            .collect();
        ecosystems.sort_by_key(|&(_, a, c)| std::cmp::Reverse(a + c));
        let advice = self
            .analysis
            .as_ref()
            .map_or(0, |a| a.recommendations.len());
        (0..self.alerts.len())
            .map(OverviewRow::Alert)
            .chain(
                ecosystems
                    .into_iter()
                    .map(|(key, artifacts, caches)| OverviewRow::Ecosystem {
                        key: key.to_owned(),
                        artifacts,
                        caches,
                    }),
            )
            .chain((0..advice).map(OverviewRow::Advice))
            .collect()
    }

    /// Opens the selected row: Cleanup or Tool caches for an ecosystem or a project, Rules for
    /// a failing rule, and for an alert the tab that shows what grew.
    pub(crate) fn open_overview_row(&mut self) -> Vec<Effect> {
        let Some(row) = self.overview_rows().into_iter().nth(self.sel()) else {
            return Vec::new();
        };
        let (tab, filter) = match row {
            OverviewRow::Alert(i) => {
                let Some(a) = self.alerts.get(i) else {
                    return Vec::new();
                };
                let key = a.key.as_deref().unwrap_or_default();
                match a.scope {
                    AlertScope::Total => (Tab::Explorer, String::new()),
                    AlertScope::Cleanable => (Tab::Cleanup, String::new()),
                    AlertScope::Ecosystem => (Tab::Cleanup, format!("{ECO_FILTER}{key}")),
                    AlertScope::Project => (Tab::Cleanup, key.to_owned()),
                }
            }
            OverviewRow::Ecosystem { key, artifacts, .. } => {
                let tab = if artifacts > 0 {
                    Tab::Cleanup
                } else {
                    Tab::Caches
                };
                (tab, format!("{ECO_FILTER}{key}"))
            }
            OverviewRow::Advice(i) => {
                let Some(r) = self
                    .analysis
                    .as_ref()
                    .and_then(|a| a.recommendations.get(i))
                else {
                    return Vec::new();
                };
                let tab = match r.kind {
                    RecommendationKind::Failing => Tab::Rules,
                    RecommendationKind::Regrowing | RecommendationKind::Stale => Tab::Cleanup,
                };
                (tab, r.subject.clone())
            }
        };
        let effects = self.switch(tab);
        self.filter = filter;
        self.set_sel(0);
        effects
    }
}

/// One character for each value, from the lowest bar for 0 to the full bar for the largest.
pub fn sparkline(values: &[u64], ascii: bool) -> String {
    let bars: &[char] = if ascii {
        &['_', '.', '-', '=', '#']
    } else {
        &[
            '\u{2581}', '\u{2582}', '\u{2583}', '\u{2584}', '\u{2585}', '\u{2586}', '\u{2587}',
            '\u{2588}',
        ]
    };
    let max = values.iter().copied().max().unwrap_or(0).max(1);
    let top = bars.len() as u64 - 1;
    values
        .iter()
        .map(|&v| bars[usize::try_from(v * top / max).unwrap_or(0)])
        .collect()
}

#[cfg(test)]
mod tests {
    use dclean_app::{Alert, AlertCheck, Analysis, Recommendation};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::model::tests::{candidate, scanned};
    use crate::model::{Action, Loaded};

    fn model() -> Model {
        let mut m = scanned();
        let mut web = candidate("/home/u/web/node_modules", "node", 300, None);
        web.ecosystem = "js".into();
        let mut target = candidate("/home/u/api/target", "cargo", 900, None);
        target.ecosystem = "rust".into();
        m.update(Action::Loaded(Loaded::Candidates(vec![web, target])));
        m.update(Action::Loaded(Loaded::Analysis(Box::new(Analysis {
            recommendations: vec![
                Recommendation {
                    kind: RecommendationKind::Stale,
                    subject: "/home/u/old".into(),
                    bytes: 1,
                    count: 40,
                },
                Recommendation {
                    kind: RecommendationKind::Failing,
                    subject: "cargo".into(),
                    bytes: 0,
                    count: 3,
                },
            ],
            ..Analysis::default()
        }))));
        m
    }

    #[test]
    fn rows_list_the_largest_ecosystem_first_then_the_advice() {
        let mut m = model();
        let mut terminal = Terminal::new(TestBackend::new(80, 40)).expect("test terminal");
        terminal
            .draw(|f| crate::ui::render(f, &mut m))
            .expect("draw");
        let text = terminal.backend().to_string();
        let line = |want: &str| text.lines().position(|l| l.contains(want));

        let (rust, js) = (line("rust"), line("js"));
        assert!(rust.is_some() && rust < js, "rust before js in {text}");
        let advice = line("/home/u/old");
        assert!(js < advice, "the advice after the ecosystems in {text}");
    }

    #[test]
    fn enter_opens_cleanup_filtered_to_the_ecosystem() {
        let mut m = model();
        m.update(Action::Down);
        m.update(Action::Enter);

        assert_eq!(m.tab, Tab::Cleanup);
        assert_eq!(m.filter, "eco:js");
        let paths: Vec<&str> = m
            .visible()
            .iter()
            .map(|&i| m.candidates[i].path.as_str())
            .collect();
        assert_eq!(paths, ["/home/u/web/node_modules"]);
    }

    #[test]
    fn enter_opens_cleanup_for_a_stale_project_and_rules_for_a_failing_rule() {
        let mut m = model();
        m.update(Action::Down);
        m.update(Action::Down);
        m.update(Action::Enter);
        assert_eq!((m.tab, m.filter.as_str()), (Tab::Cleanup, "/home/u/old"));

        let mut m = model();
        for _ in 0..3 {
            m.update(Action::Down);
        }
        m.update(Action::Enter);
        assert_eq!((m.tab, m.filter.as_str()), (Tab::Rules, "cargo"));
    }

    #[test]
    fn alert_row_comes_first_and_enter_opens_cleanup_for_its_ecosystem() {
        let mut m = model();
        let alert = |rule_id: &str, scope, key: Option<&str>| Alert {
            rule_id: rule_id.into(),
            scope,
            key: key.map(Into::into),
            baseline: 100,
            current: 300,
            change: 200,
            percent: Some(200.0),
            growth_bytes: Some(50),
            growth_percent: None,
            command: String::new(),
        };
        m.update(Action::Loaded(Loaded::Alerts(AlertCheck {
            root: "/home/u".into(),
            current_at: None,
            baseline_at: None,
            reason: None,
            alerts: vec![
                alert("js-growth", AlertScope::Ecosystem, Some("js")),
                alert("app", AlertScope::Project, Some("/home/u/api")),
                alert("all", AlertScope::Total, None),
            ],
        })));
        let mut terminal = Terminal::new(TestBackend::new(80, 40)).expect("test terminal");
        terminal
            .draw(|f| crate::ui::render(f, &mut m))
            .expect("draw");
        let text = terminal.backend().to_string();
        let line = |want: &str| text.lines().position(|l| l.contains(want));

        assert_eq!(m.overview_rows()[0], OverviewRow::Alert(0));
        let alert_line = line("js-growth");
        assert!(alert_line.is_some() && alert_line < line("rust"), "{text}");
        assert!(text.contains("threshold +50 B"), "{text}");

        m.update(Action::Enter);
        assert_eq!((m.tab, m.filter.as_str()), (Tab::Cleanup, "eco:js"));
        let paths: Vec<&str> = m
            .visible()
            .iter()
            .map(|&i| m.candidates[i].path.as_str())
            .collect();
        assert_eq!(paths, ["/home/u/web/node_modules"]);

        m.update(Action::Tab(Tab::Overview));
        m.update(Action::Down);
        m.update(Action::Enter);
        assert_eq!((m.tab, m.filter.as_str()), (Tab::Cleanup, "/home/u/api"));
    }

    #[test]
    fn sparkline_scales_to_the_largest_value() {
        assert_eq!(sparkline(&[0, 5, 10], true), "_-#");
        assert_eq!(sparkline(&[], false), "");
    }
}
