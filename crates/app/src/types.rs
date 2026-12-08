//! The types of the app API in docs/api.md. `bindings.ts` is generated from them.

use dclean_core::{Config, RuleOrigin, Safety};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::ipc::GuiRequest;

/// The error of every operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct AppError {
    pub message: String,
}

// AppError does not implement Display, so this blanket impl does not overlap `From<T> for T`.
impl<E: std::fmt::Display> From<E> for AppError {
    fn from(e: E) -> Self {
        Self {
            message: e.to_string(),
        }
    }
}

impl AppError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct AppState {
    pub root: String,
    pub scanning: bool,
    pub summary: Option<ScanSummary>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ScanSummary {
    pub total_bytes: u64,
    pub entries: u64,
    pub unreadable: u64,
    pub cleanable_bytes: u64,
    pub candidates: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ScanProgress {
    pub entries: u64,
    pub bytes: u64,
    pub current: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct TreeEntry {
    pub node: u32,
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
    pub descendants: u32,
    pub cleanable_bytes: u64,
    /// The ecosystem of the rule when this entry is a candidate.
    pub ecosystem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct PathCrumb {
    pub node: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Candidate {
    pub path: String,
    pub size: u64,
    pub rule_id: String,
    pub rule_name: String,
    pub ecosystem: String,
    pub safety: Safety,
    pub marker: Option<String>,
    pub clean_cmd: Option<String>,
    pub restore: String,
    /// The project folder of a project candidate; null for a global cache.
    pub project: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum RuleKind {
    Project,
    Cache,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RuleView {
    pub id: String,
    pub name: String,
    pub ecosystem: String,
    pub safety: Safety,
    pub kind: RuleKind,
    pub markers: Vec<String>,
    pub dirs: Vec<String>,
    pub paths: Vec<String>,
    pub clean_cmd: Option<String>,
    pub restore: String,
    pub enabled: bool,
    pub min_age_days: u32,
    pub min_size: u64,
    pub keep_newest: u32,
    pub command_only: bool,
    pub origin: RuleOrigin,
    /// The file in `rules.d` that defines the rule; `None` for a built-in rule.
    pub file: Option<String>,
    pub found_bytes: u64,
    pub found_count: u64,
}

/// What a draft rule finds now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RuleTest {
    /// False for a project rule before the first scan: there is no tree to match.
    pub scanned: bool,
    pub count: u64,
    pub bytes: u64,
    /// The largest matches, at most 100.
    pub paths: Vec<RuleMatch>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RuleMatch {
    pub path: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct CleanResult {
    pub path: String,
    pub ok: bool,
    pub freed_bytes: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct CommandOutput {
    pub command: String,
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum ExcludeKind {
    Protect,
    Ignore,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct ConfigView {
    pub dir: String,
    pub config: Config,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct DiskUsage {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
    pub mount: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum HistoryMethod {
    Trash,
    Delete,
    Command,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct HistoryEntry {
    /// RFC 3339, UTC.
    pub at: String,
    pub path: String,
    pub method: HistoryMethod,
    pub freed_bytes: u64,
    pub ok: bool,
    pub error: Option<String>,
    pub rule_id: String,
    pub ecosystem: String,
    /// The project folder of a project candidate; null for a global cache.
    pub project: Option<String>,
}

/// The filters of `history`. A missing or null field does not filter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct HistoryFilter {
    /// Only the cleanups at or after this Unix time, in seconds.
    pub since: Option<u64>,
    pub method: Option<HistoryMethod>,
    pub ok: Option<bool>,
    /// At most this many entries, the newest.
    pub limit: Option<u32>,
}

/// The filters of `analysis`. A missing or null field does not filter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct AnalysisFilter {
    /// Only the cleanups at or after this Unix time, in seconds.
    pub since: Option<u64>,
    /// Only the cleanups before this Unix time, in seconds.
    pub until: Option<u64>,
    pub method: Option<HistoryMethod>,
    pub ecosystem: Option<String>,
    pub rule_id: Option<String>,
    pub ok: Option<bool>,
    /// Only the projects whose folder contains this text.
    pub project: Option<String>,
}

/// The bytes freed on one day (UTC).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct DayFreed {
    /// "YYYY-MM-DD".
    pub day: String,
    /// The bytes of the successful cleanups, Trash moves included.
    pub freed_bytes: u64,
    /// The part of `freed_bytes` moved to the Trash: it is free only when the Trash is emptied.
    pub trashed_bytes: u64,
    /// The successful cleanups.
    pub cleanups: u32,
    pub failures: u32,
}

/// The cleanups of one ecosystem or one project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct GroupTotal {
    pub key: String,
    pub freed_bytes: u64,
    pub cleanups: u32,
    pub failures: u32,
}

/// The failed cleanups of one rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RuleFailures {
    pub rule_id: String,
    pub failures: u32,
    pub cleanups: u32,
    pub last_error: Option<String>,
    pub last_path: String,
}

/// A project that holds artifacts again after a clean.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Regrowth {
    pub project: String,
    /// RFC 3339, UTC: the last successful clean of the project.
    pub cleaned_at: String,
    /// The bytes that the cleans of the project freed.
    pub freed_bytes: u64,
    /// RFC 3339, UTC: the newest scan after `cleaned_at` that found the project.
    pub scanned_at: String,
    /// The cleanable bytes of the project in that scan.
    pub cleanable_bytes: u64,
}

/// A project with artifacts and no change for a long time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct StaleProject {
    pub project: String,
    pub cleanable_bytes: u64,
    pub days_unchanged: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RecommendationKind {
    /// Clean the project on a schedule, or exclude it if the artifacts are needed.
    Regrowing,
    /// Check the rule: its cleanups fail often.
    Failing,
    /// Clean the project: nobody changed it for a long time.
    Stale,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Recommendation {
    pub kind: RecommendationKind,
    /// The project folder or the rule id.
    pub subject: String,
    pub bytes: u64,
    /// Failures for `failing`, days unchanged for `stale`, 0 for `regrowing`.
    pub count: u32,
}

/// The result of `analysis`. `docs/api.md` defines each metric.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Analysis {
    pub freed_bytes: u64,
    pub cleanups: u32,
    pub failures: u32,
    pub by_day: Vec<DayFreed>,
    pub by_ecosystem: Vec<GroupTotal>,
    pub by_project: Vec<GroupTotal>,
    pub failing_rules: Vec<RuleFailures>,
    pub regrowth: Vec<Regrowth>,
    pub stale: Vec<StaleProject>,
    pub recommendations: Vec<Recommendation>,
    /// The values for the filters, from all the cleanups.
    pub ecosystems: Vec<String>,
    pub rule_ids: Vec<String>,
}

/// What a job does with its candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum JobAction {
    Trash,
    Delete,
    /// The clean command of the rule.
    Command,
    /// Moves an item of the last uninstall plan of its app (`plan_uninstall`) to the Trash.
    Uninstall,
    /// Empties the Trash of the user. The path of the request is ignored.
    #[serde(rename = "empty_trash")]
    EmptyTrash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum JobState {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
}

impl JobState {
    /// Queued or running: the path of the job is in progress.
    pub fn is_active(self) -> bool {
        matches!(self, Self::Queued | Self::Running)
    }
}

/// One item of `start_jobs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct JobRequest {
    pub path: String,
    pub action: JobAction,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Job {
    pub id: u32,
    pub path: String,
    pub action: JobAction,
    pub state: JobState,
    pub freed_bytes: u64,
    pub error: Option<String>,
    /// The last lines of a clean command, stdout and stderr together.
    pub output: Vec<String>,
}

/// The filters of the Cleanup tab. `None` in a request leaves that filter unchanged. The GUI
/// link carries them in `GuiRequest::SetFilter` and `GuiState::filter`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Filter {
    pub query: Option<String>,
    pub safety: Option<Vec<Safety>>,
    pub ecosystem: Option<String>,
    pub min_bytes: Option<u64>,
}

/// A push from the app to the UI. Both transports send its JSON as is:
/// `{ "type": "scan_progress", "data": { ... } }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum Event {
    ScanProgress(ScanProgress),
    ScanFinished(AppState),
    /// The scan summary or in-memory tree changed after a cleanup, rule toggle, or exclusion.
    StateUpdated(AppState),
    /// A request of the MCP `gui_*` tools for the UI to apply.
    GuiCommand(GuiRequest),
    /// A job was added or changed its state, its result, or its output.
    JobUpdated(Job),
}
