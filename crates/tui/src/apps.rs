//! The actions of the Apps tab: the sizes, the system apps, the plan, and the uninstall.

use dclean_app::JobAction;
use dclean_apps::{AppSize, Confidence, InstalledApp, Scope};
use dclean_core::format_size;

use crate::model::{Confirm, Effect, Model, Pending};

/// The word of a scope in the TUI.
pub fn scope_word(scope: Scope) -> &'static str {
    match scope {
        Scope::User => "user",
        Scope::Root => "root",
        Scope::System => "system",
    }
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
