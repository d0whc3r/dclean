//! The types of the app API in docs/api.md. `bindings.ts` is generated from them.

use dclean_core::{
    AlertScope, Config, Disposition, Guard, McpConfig, ProjectGroup, RuleOrigin, Safety, SizeNote,
};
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
    pub version: String,
    pub root: String,
    pub scanning: bool,
    pub summary: Option<ScanSummary>,
    pub error: Option<String>,
    /// How the last scan ended; null before the first scan and while a scan runs.
    pub outcome: Option<ScanOutcome>,
    /// The scan export or the cached scan that the results come from; null for a finished scan
    /// of this machine.
    pub imported: Option<ImportedScan>,
    /// The folder that the last scan copied from the scan before it; null when it read every
    /// folder.
    pub grafted: Option<Grafted>,
}

/// A folder of a scan that comes from the scan before it: the scan of a parent folder copies the
/// tree of the last scan instead of reading that folder again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Grafted {
    pub path: String,
    /// When the walk of the oldest part of `path` started, RFC 3339 in UTC: the folder shows the
    /// disk as it was at that time or later.
    pub scanned_at: String,
}

/// A tree that no operation acts on: a scan export that `open_scan_export` opened, or the last
/// scan of the root from the scan cache, shown while a new scan of that root runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ImportedScan {
    /// The scanned folder, as the file recorded it.
    pub root: String,
    /// When the scan ended, RFC 3339 in UTC, as the file recorded it. The age of a cached scan.
    pub scanned_at: String,
    /// True for the cached scan: the running scan replaces it when it ends.
    pub cached: bool,
}

/// How a scan ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ScanOutcome {
    /// `summary` is set and `list_candidates` returns the measured candidates.
    Finished,
    /// The scan was cancelled: no summary, no error, and no candidates.
    Cancelled,
    /// The scan could not run: `error` says why.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ScanSummary {
    pub total_bytes: u64,
    pub entries: u64,
    /// Entries that the scan could not read; above 0, the totals are incomplete.
    pub unreadable: u64,
    /// The first 50 of them, by path.
    pub unreadable_paths: Vec<dclean_core::Unreadable>,
    pub cleanable_bytes: u64,
    pub candidates: u64,
    pub duration_ms: u64,
}

/// The step of a running scan, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ScanPhase {
    /// Reads the folder tree; `current` is the folder being read.
    Tree,
    /// Matches the project rules against the tree.
    Matching,
    /// Measures the disk, logical, and reclaimable sizes of the candidates.
    Measuring,
    /// Measures the global caches.
    Caches,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ScanProgress {
    pub phase: ScanPhase,
    /// Time since the scan started.
    pub elapsed_ms: u64,
    /// Entries read per second while the scan read the tree.
    pub entries_per_sec: u64,
    pub entries: u64,
    pub bytes: u64,
    pub current: String,
    /// Entries that the scan could not read so far.
    pub unreadable: u64,
    /// The previews found so far.
    pub candidates: u64,
    /// The tree size of the previews found so far.
    pub cleanable_bytes: u64,
    /// The items of the phase done so far, of `total`: the repositories that the artifact guard
    /// read, the candidates measured, or the cache folders measured. Both are 0 in the tree phase.
    pub done: u64,
    pub total: u64,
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
    /// The files in the subtree of the entry: 1 for a file, and no folder counts.
    pub files: u32,
    /// The newest modification time in the subtree, in Unix seconds, or `None` when every
    /// entry has mtime 0 (unknown, or at or before 1970).
    pub newest_mtime: Option<u32>,
}

/// A child of a folder that `list_folder` read from disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct FolderEntry {
    pub name: String,
    pub path: String,
    /// Disk usage in bytes, each hard-linked file once.
    pub size: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct PathCrumb {
    pub node: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Candidate {
    pub path: String,
    /// Disk usage in bytes, each hard-linked file once.
    pub size: u64,
    /// The sum of the file sizes in bytes.
    pub logical_bytes: u64,
    /// The disk bytes that a cleanup of this candidate alone frees.
    pub reclaimable_bytes: u64,
    /// A note of `size_notes` makes `reclaimable_bytes` an estimate.
    pub estimated: bool,
    pub size_notes: Vec<SizeNote>,
    pub rule_id: String,
    pub rule_name: String,
    pub ecosystem: String,
    pub safety: Safety,
    pub marker: Option<String>,
    pub clean_cmd: Option<String>,
    /// The official page of the tool that documents `clean_cmd`.
    pub docs_url: Option<String>,
    /// The command of the tool that removes one item, such as `limactl delete <instance>`.
    pub manual_cmd: Option<String>,
    /// The `[[rule.items]]` tables of the rule: `list_items` gives their rows, and `remove_item`
    /// removes one row.
    pub items: Vec<dclean_core::ItemTable>,
    pub restore: String,
    /// The rule only reports this match: it offers no cleanup, and its bytes stay out of the
    /// cleanable totals.
    pub report_only: bool,
    /// The project folder of a project candidate; null for a global cache.
    pub project: Option<String>,
    /// The project group: the Git repository and the checkout that hold the candidate, else the
    /// folder of its marker, else its parent folder. Grouping and totals by project use `key`.
    pub group: ProjectGroup,
    /// Project artifact: Git-tracked files in it, a build or install that uses it, or why the
    /// check could not run. Xcode DeviceSupport version or archive: its version or identity and
    /// whether dclean keeps it. Null for another global cache and a worktree entry.
    pub guard: Option<Guard>,
}

impl Candidate {
    /// False when the rule only reports it, Git tracks files in it, a tool uses it, the check
    /// could not run, or it is an Xcode DeviceSupport version or archive: a bulk selection skips
    /// it.
    pub fn bulk_selectable(&self) -> bool {
        !self.report_only && self.guard.as_ref().is_none_or(|g| *g == Guard::Clear)
    }

    /// The bytes that a cleanup of this candidate can free: [`dclean_core::cleanable_bytes`].
    pub fn cleanable_bytes(&self) -> u64 {
        dclean_core::cleanable_bytes(self.size, self.report_only)
    }
}

/// The sizes of a selection of candidates, measured together: a repeated or nested path counts
/// once, and a hard-linked file is reclaimable only when all its links are selected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct SelectionSize {
    /// The selected candidates, each once.
    pub count: u64,
    /// Disk usage in bytes.
    pub size: u64,
    pub logical_bytes: u64,
    pub reclaimable_bytes: u64,
    pub estimated: bool,
    pub size_notes: Vec<SizeNote>,
    /// The free space of each volume after the cleanup of the selection.
    pub free: crate::FreeAfter,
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
    /// One line built from the fields: what the rule matches and how safe it is to free.
    pub summary: String,
    /// What the safety level means for the space of the rule.
    pub safety_note: String,
    pub description: Option<String>,
    pub ecosystem: String,
    pub safety: Safety,
    pub kind: RuleKind,
    pub markers: Vec<String>,
    pub dirs: Vec<String>,
    pub paths: Vec<String>,
    pub clean_cmd: Option<String>,
    pub docs_url: Option<String>,
    /// The command of the tool that removes one item, such as `limactl delete <instance>`.
    pub manual_cmd: Option<String>,
    /// The `[[rule.items]]` tables of the rule: `list_items` gives their rows, and `remove_item`
    /// removes one row.
    pub items: Vec<dclean_core::ItemTable>,
    pub restore: String,
    pub enabled: bool,
    pub min_age_days: u32,
    pub min_size: u64,
    pub keep_newest: u32,
    pub command_only: bool,
    pub origin: RuleOrigin,
    /// The file in `rules.d` that defines the rule; `None` for a built-in rule.
    pub file: Option<String>,
    /// True when dclean only reports the matches: the rule cleans only with its command, and it
    /// has none. The matches stay out of the cleanable totals.
    pub report_only: bool,
    /// The check of the rule against the official documentation of its tool.
    pub disposition: Option<Disposition>,
    pub found_bytes: u64,
    pub found_count: u64,
    /// What the last scan and the last cache measure say about the rule.
    pub state: RuleState,
    /// Why the rule is in `state`, in words.
    pub state_reason: String,
}

/// What the last scan and the last cache measure say about a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RuleState {
    /// The rule is off.
    Off,
    /// No finished scan or cache measure evaluated the rule since its last change.
    NotEvaluated,
    /// The last scan or cache measure evaluated the rule and found nothing.
    NoMatch,
    /// The rule found matches that dclean only reports.
    ReportOnly,
    /// The rule found matches that a cleanup can free.
    Found,
}

/// The details of a rule, built from its fields, and what the last scan found for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RuleDetails {
    pub rule: RuleView,
    /// Each cache path, expanded for this machine.
    pub paths: Vec<RulePath>,
    /// What a cleanup does: the move to the Trash, or the clean command and where it runs.
    pub cleaning: String,
    /// The limits in words, or that the rule has none.
    pub limits: String,
    /// Where the rule comes from.
    pub source: String,
    /// The largest matches of the last scan or cache measure, at most 5.
    pub largest: Vec<RuleMatch>,
}

/// A cache path of a rule on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RulePath {
    /// The path as the rule writes it.
    pub path: String,
    /// The absolute path or glob on this machine; `None` for a path that the rule check refuses.
    pub expanded: Option<String>,
    /// True when the path, or an entry that the glob names, exists.
    pub exists: bool,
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
    /// Why the rule finds nothing, only when `count` is 0.
    pub notes: Vec<String>,
    /// Each absolute path of the rule below the home folder, with its `~/` form.
    pub home_paths: Vec<HomePath>,
}

/// What an import does with one rule of a TOML text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RuleImportCheck {
    pub id: String,
    pub name: String,
    pub status: RuleImportStatus,
    /// The origin of the rule with the same id that the import replaces.
    pub replaces: Option<RuleOrigin>,
    /// Why the rule cannot be imported, only for `invalid`.
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum RuleImportStatus {
    New,
    Replaces,
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct HomePath {
    pub path: String,
    pub portable: String,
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

/// What one `exclude_paths` or `edit_exclusion` call added. `undo_exclusions` puts back the
/// `protected` and `ignored` lists from before that call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ExclusionChange {
    pub kind: ExcludeKind,
    /// The paths that the action added; a path that was already listed is not here.
    pub added: Vec<String>,
    /// The `exclusions_epoch` right after the action; an undo needs it unchanged.
    pub epoch: u64,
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
    /// The local snapshots of the volume; `None` when the filesystem has no snapshot analysis.
    pub local_snapshots: Option<u32>,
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
    /// The safety level of the rule when the cleanup ran.
    pub safety: Safety,
    /// The exact command of a cleanup by command; null for the Trash and delete.
    pub command: Option<String>,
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
    /// The part of `freed_bytes` freed by a clean command. The rest was deleted.
    pub command_bytes: u64,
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
    /// The rule of the last successful clean of the project.
    pub rule_id: String,
    /// The ecosystem of that rule.
    pub ecosystem: String,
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

/// A folder named `tries`, `experiments`, or `worktrees` with no write for a long time. It is a
/// report only, with no clean action, because the match is by name only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct StaleExperiment {
    pub path: String,
    pub size: u64,
    /// Days since the newest write in the folder.
    pub days_unwritten: u32,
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

/// A value in the newest scan against the scan before it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
pub struct Delta {
    pub current: u64,
    pub previous: u64,
    /// `current - previous`: negative when the value went down.
    pub change: i64,
    /// The change as a percent of `previous`; null when `previous` is 0.
    pub percent: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum DeltaStatus {
    /// Only in the newest scan.
    New,
    /// Not found in the newest scan: it was cleaned, moved, renamed, or a rule no longer matches.
    Gone,
    Grown,
    Reduced,
    Unchanged,
}

/// The cleanable bytes of one ecosystem or one project folder in the two scans.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct GroupDelta {
    pub key: String,
    pub status: DeltaStatus,
    pub delta: Delta,
}

/// The result of `scan_diff`: the newest scan of a folder against the scan before it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct ScanDiff {
    pub root: String,
    /// RFC 3339 times of the two scans; null when the scan does not exist.
    pub current_at: Option<String>,
    pub previous_at: Option<String>,
    /// Why there is no comparison; then the totals are null and the groups are empty.
    pub reason: Option<String>,
    /// Why the numbers can come from a change of the rules and not of the disk.
    pub caution: Option<String>,
    pub total: Option<Delta>,
    pub cleanable: Option<Delta>,
    /// Largest change first.
    pub by_ecosystem: Vec<GroupDelta>,
    pub by_project: Vec<GroupDelta>,
}

/// The result of `check_alerts`: the alert rules of `config.toml` against the newest scan of a
/// folder and the newest earlier scan of it under the same rules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct AlertCheck {
    pub root: String,
    /// RFC 3339 times of the two scans; null when the scan does not exist.
    pub current_at: Option<String>,
    pub baseline_at: Option<String>,
    /// Why nothing was compared; then `alerts` is empty.
    pub reason: Option<String>,
    pub alerts: Vec<Alert>,
}

/// An alert rule whose growth reached a threshold. It only reports: it never cleans.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct Alert {
    pub rule_id: String,
    pub scope: AlertScope,
    /// The ecosystem of the rule, or its project path with `~/` expanded.
    pub key: Option<String>,
    /// Bytes in the baseline scan and in the newest scan.
    pub baseline: u64,
    pub current: u64,
    pub change: i64,
    /// Null when the baseline is zero.
    pub percent: Option<f64>,
    /// The thresholds of the rule.
    pub growth_bytes: Option<u64>,
    pub growth_percent: Option<f64>,
    /// The command that shows what grew.
    pub command: String,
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
    pub stale_experiments: Vec<StaleExperiment>,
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
    /// Moves a member of a group of the last `find_duplicates` result to the Trash.
    Duplicate,
    /// Moves an entry that the Explorer listed (`list_children` or `list_folder`) to the Trash.
    Entry,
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

/// The rows of one `[[rule.items]]` table of a cache, from `list_items`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ItemList {
    /// The kind of item, such as `machine`; `remove_item` takes it as `table`.
    pub name: String,
    pub format: dclean_core::ItemFormat,
    /// The placeholders of `remove`, in the order of the `values` of each row.
    pub fields: Vec<String>,
    /// The command that removes one row; null for subfolders, which go to the Trash.
    pub remove: Option<String>,
    pub rows: Vec<ItemEntry>,
    /// Why the list failed; the table then has no rows.
    pub error: Option<String>,
}

/// One row of an [`ItemList`]: the values of the placeholders (for subfolders, the path below
/// the cache), an optional label, and the size of a subfolder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ItemEntry {
    pub values: Vec<String>,
    pub label: Option<String>,
    pub size: Option<u64>,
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

/// How a `find_duplicates` or `resume_duplicates` ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum DuplicateSearch {
    Finished {
        found: dclean_core::Duplicates,
    },
    /// `pause_duplicates` stopped it, and the config folder keeps it for `resume_duplicates`.
    Paused {
        paused: PausedDuplicates,
    },
    /// `cancel_duplicates` or a newer search stopped it.
    Cancelled,
}

/// A paused duplicate search: what it reads, and how far it got.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct PausedDuplicates {
    pub roots: Vec<String>,
    pub references: Vec<String>,
    pub min_size: u64,
    /// When it paused, in seconds since the Unix epoch.
    pub paused_at: u64,
    /// The last progress before the pause.
    pub progress: dclean_core::DuplicatesProgress,
}

/// A push from the app to the UI. Both transports send its JSON as is:
/// `{ "type": "scan_progress", "data": { ... } }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum Event {
    ScanProgress(ScanProgress),
    /// A preview of a project candidate while the scan runs: its sizes are the tree size, not
    /// measured, and it cannot be cleaned until the scan ends.
    ScanFound(Box<Candidate>),
    /// The scan ended: `outcome` says how. It comes once per scan, and never for a scan that a
    /// newer scan replaced.
    ScanEnded(AppState),
    /// The scan summary or in-memory tree changed after a cleanup, rule toggle, or exclusion.
    StateUpdated(AppState),
    /// A request of the MCP `gui_*` tools for the UI to apply.
    GuiCommand(GuiRequest),
    /// A job was added or changed its state, its result, or its output.
    JobUpdated(Job),
    /// The progress of a running `find_duplicates`.
    DuplicatesProgress(dclean_core::DuplicatesProgress),
    /// `start_apps` started to read the installed apps in these app folders. The `app_*` events
    /// of a run never come after the start of a newer run.
    AppsStarted(Vec<String>),
    /// The installed apps, and the sizes kept from an earlier run.
    AppsFound(AppsFound),
    /// An app without a kept size is measured.
    AppsProgress(AppsProgress),
    /// The run of `start_apps` ended.
    AppsEnded(AppsEnded),
    /// A newer release replaced the binary of `dclean web` or the TUI: a restart starts it.
    UpdateReady(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct AppsFound {
    /// By name.
    pub apps: Vec<dclean_apps::InstalledApp>,
    pub sizes: Vec<dclean_apps::AppSize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct AppsProgress {
    /// The apps with a size so far, the kept sizes and `size` included.
    pub done: u32,
    pub total: u32,
    /// The name of the app that was just measured.
    pub current: String,
    pub size: dclean_apps::AppSize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct AppsEnded {
    pub apps: u32,
    /// The apps whose size is incomplete: their `partial` says why.
    pub partial: u32,
    /// The folders that make the size of two or more apps incomplete, the most apps first.
    pub unreadable: Vec<AppsUnreadable>,
    pub duration_ms: u64,
}

/// A folder that cannot be read, and the apps whose size it makes incomplete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct AppsUnreadable {
    pub path: std::path::PathBuf,
    pub reason: dclean_core::UnreadableReason,
    pub apps: u32,
}

/// The version of every JSON document of the CLI and the MCP server. docs/api.md has the
/// compatibility policy: a new field keeps it, and a removed or renamed field raises it.
pub const JSON_SCHEMA_VERSION: u32 = 1;

/// `value` as a JSON document: an object with `schema_version` at the top level. An array or a
/// scalar is refused, so its caller names it under a key.
pub fn json_document(value: &impl Serialize) -> Result<serde_json::Value, AppError> {
    let mut value = serde_json::to_value(value)?;
    let object = value
        .as_object_mut()
        .ok_or_else(|| AppError::new("a JSON document must be an object"))?;
    object.insert("schema_version".into(), JSON_SCHEMA_VERSION.into());
    Ok(value)
}

/// What a cleanup does to one candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlanAction {
    Trash,
    Delete,
    Command,
    /// Adds the path to `ignored` in the config; nothing on disk changes.
    Ignore,
}

/// One candidate of a cleanup plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanPlanItem {
    pub path: String,
    pub size: u64,
    pub logical_bytes: u64,
    pub reclaimable_bytes: u64,
    pub rule_id: String,
    pub safety: Safety,
    pub action: PlanAction,
    pub clean_cmd: Option<String>,
}

/// What a cleanup will do, before it runs. The app checks each item again when it runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanPlan {
    pub schema_version: u32,
    /// The disk usage of all the items together, each shared byte once.
    pub total_bytes: u64,
    pub logical_bytes: u64,
    pub reclaimable_bytes: u64,
    pub estimated: bool,
    pub size_notes: Vec<SizeNote>,
    pub items: Vec<CleanPlanItem>,
}

impl CleanPlan {
    /// The plan of `items`, with the totals of `selection`, their measure together.
    pub fn new(items: Vec<CleanPlanItem>, selection: SelectionSize) -> Self {
        Self {
            schema_version: JSON_SCHEMA_VERSION,
            total_bytes: selection.size,
            logical_bytes: selection.logical_bytes,
            reclaimable_bytes: selection.reclaimable_bytes,
            estimated: selection.estimated,
            size_notes: selection.size_notes,
            items,
        }
    }
}

/// The result of a cleanup for one path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanItemReport {
    pub path: String,
    pub method: HistoryMethod,
    pub ok: bool,
    pub freed_bytes: u64,
    /// The bytes moved to the Trash: they are freed only when the Trash is emptied.
    pub trashed_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// The result of a cleanup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanReport {
    pub results: Vec<CleanItemReport>,
    pub freed_bytes: u64,
    pub trashed_bytes: u64,
    pub remaining_reclaimable_bytes: u64,
    pub failed: usize,
}

/// One call of an MCP tool, from `history.db`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct McpCall {
    /// The row id in `history.db`.
    pub id: u32,
    /// RFC 3339, UTC.
    pub at: String,
    pub tool: String,
    /// A short summary of the arguments, such as the paths or the app id.
    pub args: String,
    pub ok: bool,
    pub error: Option<String>,
    /// The bytes that the call moved to the Trash.
    pub trashed_bytes: u64,
}

/// The calls of one MCP tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct McpToolStats {
    pub tool: String,
    pub calls: u32,
    pub errors: u32,
    pub trashed_bytes: u64,
    /// RFC 3339, UTC.
    pub last_at: String,
}

/// The MCP calls of one day (UTC).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct McpDay {
    /// "YYYY-MM-DD".
    pub day: String,
    pub calls: u32,
    pub errors: u32,
    pub trashed_bytes: u64,
}

/// The result of `mcp_stats`: every recorded MCP call.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct McpStats {
    pub calls: u32,
    pub errors: u32,
    pub trashed_bytes: u64,
    pub last_call: Option<McpCall>,
    /// The most called tool first.
    pub tools: Vec<McpToolStats>,
    /// The oldest day first.
    pub by_day: Vec<McpDay>,
}

/// The result of `mcp_status`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct McpStatus {
    pub config: McpConfig,
    /// The command that registers the server in Claude Code, with the full path of `dclean`.
    pub register_command: String,
    /// The path of the `dclean` binary in the commands and snippets: a full path, or the bare
    /// name `dclean` when dclean cannot find the CLI.
    pub binary: String,
    /// True when an app answers on the GUI link socket now.
    pub link_live: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_document_adds_the_version_and_refuses_an_array() {
        let report = CleanReport {
            results: vec![],
            freed_bytes: 0,
            trashed_bytes: 0,
            remaining_reclaimable_bytes: 0,
            failed: 0,
        };
        let document = json_document(&report).unwrap();
        assert_eq!(document["schema_version"], JSON_SCHEMA_VERSION);
        assert_eq!(document["failed"], 0);
        assert!(json_document(&[1, 2]).is_err());
    }
}
