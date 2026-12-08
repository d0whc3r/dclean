//! The actions of the Apps tab: the sizes, the system apps, the plan, and the uninstall.

use std::time::Instant;

use dclean_app::{Event, JobAction};
use dclean_apps::{AppSize, Confidence, InstalledApp, Scope};
use dclean_core::format_size;

use crate::model::{Confirm, Effect, Model, Pending};
use crate::ui::clean;

/// The word of a scope in the TUI.
pub fn scope_word(scope: Scope) -> &'static str {
    match scope {
        Scope::User => "user",
        Scope::Root => "root",
        Scope::System => "system",
    }
}

/// The mark before a size that counts less than the real size.
pub fn at_least(ascii: bool) -> &'static str {
    if ascii { ">=" } else { "\u{2265}" }
}

/// The text of a size that is not measured yet.
pub fn size_text(bytes: Option<u64>) -> String {
    bytes.map_or_else(|| "-".into(), format_size)
}

impl Model {
    pub fn current_app(&self) -> Option<&InstalledApp> {
        self.current().and_then(|i| self.apps.as_deref()?.get(i))
    }

    pub fn app_size(&self, app: &InstalledApp) -> Option<&AppSize> {
        self.app_sizes
            .as_deref()?
            .iter()
            .find(|s| s.path == app.path)
    }

    /// The size of the app and of its leftovers, 0 until it is measured.
    pub fn app_total(&self, app: &InstalledApp) -> u64 {
        self.app_size(app)
            .map_or(0, |s| s.app_bytes.unwrap_or(0) + s.leftover_bytes)
    }

    /// Takes an `app_*` event of the read of the apps: the list and the sizes grow as they come.
    pub(crate) fn apps_event(&mut self, event: Event) {
        match event {
            // The rows of the last read stay until the new list comes.
            Event::AppsStarted(_) => self.apps_run = Some((Instant::now(), None)),
            Event::AppsFound(found) => {
                self.apps = Some(found.apps);
                self.app_sizes = Some(found.sizes);
            }
            Event::AppsProgress(p) => {
                let sizes = self.app_sizes.get_or_insert_default();
                sizes.retain(|s| s.path != p.size.path);
                sizes.push(p.size.clone());
                if let Some((_, last)) = &mut self.apps_run {
                    *last = Some(p);
                }
            }
            Event::AppsEnded(end) => {
                self.apps_run = None;
                // The rows keep their place while the sizes come, and sort once at the end.
                self.sort_lists();
                if end.partial > 0 {
                    let mut text = format!(
                        "{} of {} app sizes are incomplete ({})",
                        end.partial,
                        end.apps,
                        at_least(self.ascii)
                    );
                    for folder in &end.unreadable {
                        text.push_str(&format!(
                            "; {} cannot be read for {} apps",
                            clean(&folder.path.to_string_lossy()),
                            folder.apps
                        ));
                    }
                    self.message = Some(text);
                }
            }
            _ => {}
        }
    }

    /// The note of the Apps title while the apps are read: the apps done of the total, the last
    /// app measured, and the time it has run.
    pub fn apps_note(&self) -> String {
        let Some((started, progress)) = &self.apps_run else {
            return String::new();
        };
        let secs = started.elapsed().as_secs();
        match progress {
            Some(p) => format!(
                " (measuring {} of {}: {}, {secs}s)",
                p.done, p.total, p.current
            ),
            None => format!(" (reading the app folders, {secs}s)"),
        }
    }

    pub(crate) fn toggle_system(&mut self) {
        self.show_system = !self.show_system;
        self.set_sel(0);
    }

    /// Asks the app for the plan of the selected app.
    pub(crate) fn open_plan(&mut self) -> Vec<Effect> {
        self.details = true;
        self.current_app()
            .map(|a| vec![Effect::PlanApp(a.id.clone())])
            .unwrap_or_default()
    }

    /// Asks before the high and medium items of the plan of the selected app go to the Trash.
    pub(crate) fn ask_uninstall(&mut self) {
        let Some(app) = self.current_app() else {
            return;
        };
        if app.scope == Scope::System {
            self.message = Some(format!(
                "{} is a protected system app: dclean never removes it",
                app.name
            ));
            return;
        }
        let Some(plan) = self.plan.as_ref().filter(|p| p.app.path == app.path) else {
            self.message = Some("press Enter to see the plan first".into());
            return;
        };
        let items: Vec<_> = plan
            .items
            .iter()
            .filter(|i| i.confidence >= Confidence::Medium && !i.needs_root)
            .collect();
        if items.is_empty() {
            self.message = Some("nothing that dclean can move: the items need root".into());
            return;
        }
        let running = plan
            .running
            .then(|| format!("{} is running: quit it first", app.name));
        self.confirm = Some(Confirm {
            bytes: items.iter().map(|i| i.size).sum(),
            pending: Pending::Jobs(
                JobAction::Uninstall,
                items.iter().map(|i| i.path.display().to_string()).collect(),
            ),
            typed: String::new(),
            size: None,
        });
        self.message = running;
    }
}
