// The one module that talks to the Rust core. It picks the transport at run time: Tauri IPC in the
// desktop app, HTTP and Server-Sent Events when `dclean web` serves the UI (docs/api.md).
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { resourceDir } from '@tauri-apps/api/path'
import { open, save } from '@tauri-apps/plugin-dialog'

import type {
  AlertCheck,
  Analysis,
  AnalysisFilter,
  AppState,
  Candidate,
  CleanResult,
  CommandOutput,
  ConfigView,
  DiskUsage,
  DuplicateSearch,
  DuplicatesProgress,
  Event,
  ExcludeKind,
  Exclusion,
  ExclusionChange,
  ExclusionList,
  FolderEntry,
  FolderList,
  GitReport,
  GuiRequest,
  GuiState,
  HistoryEntry,
  HistoryFilter,
  InstalledApp,
  ItemList,
  Job,
  JobRequest,
  McpCall,
  McpClient,
  McpConfig,
  McpStats,
  McpStatus,
  McpWritePlan,
  Method,
  OrphanReport,
  PathCrumb,
  PausedDuplicates,
  Plan,
  Rule,
  RuleDetails,
  RuleImportCheck,
  RuleTest,
  RuleView,
  ScanDiff,
  ScanProgress,
  ScanRoot,
  SelectionExport,
  SelectionSize,
  StaleExperiment,
  TrashStatus,
  TreeEntry,
  Volume,
  Worktree,
} from './bindings.ts'
import { ApiError, kindOf, messageOf } from './errors.ts'

const TOKEN_KEY = 'dclean.token'

let token: string | null = null

export function isTauri(): boolean {
  return '__TAURI_INTERNALS__' in window
}

/** True in the desktop app, which has the native folder dialog `api.pickFolder`. */
export function hasFolderDialog(): boolean {
  return isTauri()
}

/**
 * The session token of `dclean web`. The first call takes it from `?token=` of the page URL, keeps
 * it in sessionStorage for a reload, and removes it from the address bar.
 */
export function sessionToken(): string {
  if (token !== null) {
    return token
  }
  const url = new URL(window.location.href)
  // An empty `?token=` counts as no token: the server never issues one.
  const fromUrl = url.searchParams.get('token') ?? ''
  if (fromUrl !== '') {
    sessionStorage.setItem(TOKEN_KEY, fromUrl)
    url.searchParams.delete('token')
    window.history.replaceState(window.history.state, '', url)
  }
  token = fromUrl === '' ? (sessionStorage.getItem(TOKEN_KEY) ?? '') : fromUrl
  return token
}

/** The JSON value of a body: null for an empty body, undefined for a body that is not JSON. */
function parseJson(text: string): unknown {
  if (text === '') {
    return null
  }
  try {
    const value: unknown = JSON.parse(text)
    return value
  } catch {
    return undefined
  }
}

async function httpCall(command: string, args: Record<string, unknown>): Promise<unknown> {
  let response: Response
  try {
    response = await fetch(`/api/${command}`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        Authorization: `Bearer ${sessionToken()}`,
      },
      body: JSON.stringify(args),
    })
  } catch (error) {
    throw new ApiError({
      kind: 'network',
      message: `dclean did not answer: ${messageOf(error)}`,
      command,
      cause: error,
    })
  }
  const { status, statusText } = response
  const body = parseJson(await response.text())
  if (response.ok && body !== undefined) {
    return body
  }
  // dclean answers each failure with an AppError, so a 5xx without one comes from a proxy that
  // cannot reach dclean.
  const fromDclean = body !== undefined && body !== null
  const proxy = !fromDclean && status >= 500
  const noJson = body === undefined ? ' with no JSON' : ''
  let message = fromDclean ? messageOf(body) : `dclean answered ${status} ${statusText}${noJson}`
  if (proxy) {
    message = `dclean did not answer: the server between answered ${status} ${statusText}`
  }
  throw new ApiError({
    kind: proxy ? 'network' : kindOf(status),
    message,
    command,
    status,
  })
}

async function tauriCall(command: string, args: Record<string, unknown>): Promise<unknown> {
  try {
    return await invoke(command, args)
  } catch (error) {
    throw new ApiError({ kind: 'server', message: messageOf(error), command, cause: error })
  }
}

async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  const result = await (isTauri() ? tauriCall(command, args) : httpCall(command, args))
  // The Rust side returns the JSON of the type that docs/api.md names for each command.
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion
  return result as T
}

type EventType = Event['type']
type EventData<K extends EventType> = Extract<Event, { type: K }>['data']

export function onUpdateMenu(request: () => void): Promise<() => void> {
  return listen('check-for-updates', request)
}

export async function isTranslocated(): Promise<boolean> {
  return (await resourceDir()).includes('/AppTranslocation/')
}

const APP_EVENT = 'app_event'
let events: EventSource | null = null

function parseEvent(text: string): Event {
  // The server sends the JSON of the Rust `Event` enum.
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion
  return JSON.parse(text) as Event
}

/** Calls `callback` with the data of each event of `type` (docs/api.md, Events). */
function subscribe<K extends EventType>(
  type: K,
  callback: (data: EventData<K>) => void,
): () => void {
  const deliver = (event: Event) => {
    if (event.type === type) {
      // `type` narrows the union, but TypeScript cannot follow it through the generic.
      // oxlint-disable-next-line typescript/no-unsafe-type-assertion
      callback(event.data as EventData<K>)
    }
  }
  if (isTauri()) {
    const stop = listen<Event>(APP_EVENT, (event) => deliver(event.payload))
    return () => {
      void (async () => (await stop)())()
    }
  }
  // ponytail: one EventSource for the life of the page; it reconnects by itself after an error.
  events ??= new EventSource(`/api/events?token=${encodeURIComponent(sessionToken())}`)
  const source = events
  const handler = (message: MessageEvent<string>) => deliver(parseEvent(message.data))
  source.addEventListener('message', handler)
  return () => source.removeEventListener('message', handler)
}

/**
 * Saves the text of `command` as the file `name`: the native save dialog and a write by the app
 * (`command` with `path`) in the desktop app, a download in the browser. False when the dialog is
 * cancelled.
 */
async function saveFile(command: string, args: Record<string, unknown>, name: string) {
  const extension = name.split('.').at(-1) ?? ''
  if (isTauri()) {
    const filter = { name: extension.toUpperCase(), extensions: [extension] }
    const path = await save({ defaultPath: name, filters: [filter] })
    if (path === null) {
      return false
    }
    await call(command, { ...args, path })
    return true
  }
  const text = await call<string>(command, args)
  const link = document.createElement('a')
  link.href = URL.createObjectURL(new Blob([text], { type: `application/${extension}` }))
  link.download = name
  link.click()
  URL.revokeObjectURL(link.href)
  return true
}

/** One async method per operation of docs/api.md, and its events. */
export const api = {
  getState: () => call<AppState>('get_state'),
  /** `dclean web` only: the version that replaced its binary and waits for a restart. */
  updateStatus: () => call<string | null>('update_status'),
  /** `dclean web` only: restarts into that version, on the same port with the same token. */
  restartForUpdate: () => call<null>('restart_for_update'),
  startScan: (root: string | null) => call<null>('start_scan', { root }),
  cancelScan: () => call<null>('cancel_scan'),
  listChildren: (node: number) => call<TreeEntry[]>('list_children', { node }),
  listFolder: (path: string) => call<FolderEntry[]>('list_folder', { path }),
  nodePath: (node: number) => call<PathCrumb[]>('node_path', { node }),
  entryAt: (path: string) => call<TreeEntry>('entry_at', { path }),
  /** Shows a scan result in the file manager; it runs no file. */
  revealPath: (path: string) => call<null>('reveal_path', { path }),
  listCandidates: () => call<Candidate[]>('list_candidates'),
  listCaches: () => call<Candidate[]>('list_caches'),
  refreshCaches: () => call<Candidate[]>('refresh_caches'),
  measureSelection: (paths: string[]) => call<SelectionSize>('measure_selection', { paths }),
  exportSelection: (paths: string[]) => call<SelectionExport>('export_selection', { paths }),
  listRules: () => call<RuleView[]>('list_rules'),
  clean: (paths: string[], method: Method) => call<CleanResult[]>('clean', { paths, method }),
  runCleanCommand: (path: string) => call<CommandOutput>('run_clean_command', { path }),
  listWorktrees: () => call<Worktree[]>('list_worktrees'),
  /** The stale experiments of the last scan: a report only, with no clean action. */
  listStaleExperiments: () => call<StaleExperiment[]>('list_stale_experiments'),
  /** Reads the GitHub pull request of each pushed worktree with `gh`; a scan never does. */
  checkWorktreePrs: () => call<Worktree[]>('check_worktree_prs'),
  cleanWorktrees: (paths: string[], deleteBranch: boolean) =>
    call<CleanResult[]>('clean_worktrees', { paths, deleteBranch }),
  startJobs: (items: JobRequest[]) => call<Job[]>('start_jobs', { items }),
  /** Lists the rows of each items table of the rule of a cache: the rows that `removeItem` takes. */
  listItems: (path: string) => call<ItemList[]>('list_items', { path }),
  gitState: (path: string) => call<GitReport | null>('git_state', { path }),
  /** Starts one job for each row (its values) of an items table of a cache: a command, or the
   * Trash. The jobs of one cache run one after another. */
  removeItems: (path: string, table: string, rows: string[][]) =>
    call<Job[]>('remove_items', { path, table, rows }),
  /** Starts a job that runs the `remove_all` command of an items table of a cache. */
  removeAllItems: (path: string, table: string) => call<Job>('remove_all_items', { path, table }),
  listJobs: () => call<Job[]>('list_jobs'),
  cancelJob: (id: number) => call<null>('cancel_job', { id }),
  listApps: () => call<InstalledApp[]>('list_apps'),
  /** Reads the apps and their sizes on a thread; `onAppsEvent` brings them. */
  startApps: () => call<null>('start_apps'),
  planUninstall: (id: string) => call<Plan>('plan_uninstall', { id }),
  orphanLeftovers: () => call<OrphanReport>('orphan_leftovers'),
  findDuplicates: (roots: string[], references: string[], minSize: number | null) =>
    call<DuplicateSearch>('find_duplicates', { roots, references, minSize }),
  resumeDuplicates: (roots: string[], references: string[], minSize: number | null) =>
    call<DuplicateSearch>('resume_duplicates', { roots, references, minSize }),
  /** Stops the running search; its pending `findDuplicates` or `resumeDuplicates` ends `paused`. */
  pauseDuplicates: () => call<null>('pause_duplicates'),
  cancelDuplicates: () => call<null>('cancel_duplicates'),
  pausedDuplicates: () => call<PausedDuplicates | null>('paused_duplicates'),
  excludePaths: (paths: string[], kind: ExcludeKind) =>
    call<ExclusionChange>('exclude_paths', { paths, kind }),
  listExclusions: () => call<ExclusionList>('list_exclusions'),
  editExclusion: (from: Exclusion | null, to: Exclusion | null, epoch: number) =>
    call<ExclusionChange>('edit_exclusion', { from, to, epoch }),
  undoExclusions: (change: ExclusionChange) => call<null>('undo_exclusions', { change }),
  setRuleEnabled: (id: string, enabled: boolean) => call<null>('set_rule_enabled', { id, enabled }),
  saveRule: (rule: Rule) => call<null>('save_rule', { rule }),
  deleteRule: (id: string) => call<null>('delete_rule', { id }),
  /** Opens the official documentation page of the clean command of a rule. */
  openRuleDocs: (id: string) => call<null>('open_rule_docs', { id }),
  ruleDetails: (id: string) => call<RuleDetails>('rule_details', { id }),
  approveRule: (id: string) => call<null>('approve_rule', { id }),
  testRule: (rule: Rule) => call<RuleTest>('test_rule', { rule }),
  /** The TOML of the rules `ids`. */
  exportRules: (ids: string[]) =>
    call<string>('export_rules', isTauri() ? { ids, path: null } : { ids }),
  /**
   * Saves the TOML of the rules `ids`: the native save dialog and a write by the app in the
   * desktop app, a download of `dclean-rules.toml` in the browser. False when the dialog is
   * cancelled.
   */
  saveRules: (ids: string[]) => saveFile('export_rules', { ids }, 'dclean-rules.toml'),
  /**
   * Saves the last scan as a scan export: the save dialog and a write by the app in the desktop
   * app, a download of `dclean-scan.json` in the browser. False when the dialog is cancelled.
   */
  saveScanExport: () => saveFile('export_scan', {}, 'dclean-scan.json'),
  /** Shows the scan export `text` read-only in place of the last scan. */
  openScanExport: (text: string) => call<AppState>('open_scan_export', { text }),
  /** A draft cache rule for the folder at `path`, for the rule editor. */
  ruleDraftFrom: (path: string) => call<Rule>('rule_draft_from', { path }),
  /** What an import of the TOML text does with each rule. Writes nothing. */
  previewRuleImport: (text: string) => call<RuleImportCheck[]>('preview_rule_import', { text }),
  importRules: (text: string, onlyValid: boolean) =>
    call<string[]>('import_rules', { text, onlyValid }),
  getConfig: () => call<ConfigView>('get_config'),
  diskUsage: (path: string | null = null) => call<DiskUsage>('disk_usage', { path }),
  trashStatus: (refresh = false) => call<TrashStatus>('trash_status', { refresh }),
  history: (filter: HistoryFilter = {}) => call<HistoryEntry[]>('history', { filter }),
  analysis: (filter: AnalysisFilter = {}) => call<Analysis>('analysis', { filter }),
  scanDiff: (root: string | null = null) => call<ScanDiff>('scan_diff', { root }),
  checkAlerts: (root: string | null = null) => call<AlertCheck>('check_alerts', { root }),
  mcpStatus: () => call<McpStatus>('mcp_status'),
  setMcpConfig: (mcp: McpConfig) => call<null>('set_mcp_config', { mcp }),
  /** The MCP clients, their setup, and what dclean finds in their config files; read-only. */
  mcpClients: () => call<McpClient[]>('mcp_clients'),
  /** The diff that Add to this client makes to the config file of `client`. Writes nothing. */
  planMcpClientWrite: (client: string) => call<McpWritePlan>('plan_mcp_client_write', { client }),
  /** Writes the entry of the plan whose diff is `diff`, after a backup. */
  writeMcpClient: (client: string, diff: string) =>
    call<McpWritePlan>('write_mcp_client', { client, diff }),
  mcpStats: () => call<McpStats>('mcp_stats'),
  /** The newest `limit` MCP tool calls, newest first. */
  mcpCalls: (limit = 100) => call<McpCall[]>('mcp_calls', { limit }),
  listFolders: (path: string | null) => call<FolderList>('list_folders', { path }),
  /** The mounted volumes, with their size and free space, for the folder browser. */
  listVolumes: () => call<Volume[]>('list_volumes'),
  scanRoots: () => call<ScanRoot[]>('scan_roots'),
  addScanRoot: (path: string) => call<ScanRoot[]>('add_scan_root', { path }),
  removeScanRoot: (path: string) => call<ScanRoot[]>('remove_scan_root', { path }),
  setDefaultScanRoot: (path: string) => call<ScanRoot[]>('set_default_scan_root', { path }),
  /** The native folder dialog; null when it is cancelled. Only when `hasFolderDialog()`. */
  pickFolder: (defaultPath: string) => open({ directory: true, defaultPath }),
  reportUiState: (state: GuiState) => call<null>('report_ui_state', { state }),
  onScanProgress: (callback: (progress: ScanProgress) => void) =>
    subscribe('scan_progress', callback),
  /** A candidate preview of the running scan, read-only until the scan ends. */
  onScanFound: (callback: (candidate: Candidate) => void) => subscribe('scan_found', callback),
  /** The end of a scan: `outcome` says whether it finished, was cancelled, or failed. */
  onScanEnded: (callback: (state: AppState) => void) => subscribe('scan_ended', callback),
  onStateUpdated: (callback: (state: AppState) => void) => subscribe('state_updated', callback),
  onGuiCommand: (callback: (request: GuiRequest) => void) => subscribe('gui_command', callback),
  onJobUpdated: (callback: (job: Job) => void) => subscribe('job_updated', callback),
  onUpdateReady: (callback: (version: string) => void) => subscribe('update_ready', callback),
  onDuplicatesProgress: (callback: (progress: DuplicatesProgress) => void) =>
    subscribe('duplicates_progress', callback),
  onAppsEvent: <K extends 'apps_started' | 'apps_found' | 'apps_progress' | 'apps_ended'>(
    type: K,
    callback: (data: EventData<K>) => void,
  ) => subscribe(type, callback),
}

export type Api = typeof api
