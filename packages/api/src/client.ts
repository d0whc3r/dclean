// The one module that talks to the Rust core. It picks the transport at run time: Tauri IPC in the
// desktop app, HTTP and Server-Sent Events when `dclean web` serves the UI (docs/api.md).
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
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
  FolderList,
  GuiRequest,
  GuiState,
  HistoryEntry,
  HistoryFilter,
  InstalledApp,
  Job,
  JobRequest,
  McpCall,
  McpConfig,
  McpStats,
  McpStatus,
  Method,
  OrphanReport,
  PathCrumb,
  PausedDuplicates,
  Plan,
  Rule,
  RuleImportCheck,
  RuleTest,
  RuleView,
  ScanDiff,
  ScanProgress,
  ScanRoot,
  SelectionSize,
  TrashStatus,
  TreeEntry,
} from './bindings.ts'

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
  const fromUrl = url.searchParams.get('token')
  if (fromUrl !== null && fromUrl !== '') {
    sessionStorage.setItem(TOKEN_KEY, fromUrl)
    url.searchParams.delete('token')
    window.history.replaceState(window.history.state, '', url)
  }
  token = fromUrl ?? sessionStorage.getItem(TOKEN_KEY) ?? ''
  return token
}

/** The message of an `AppError { message }`, of a plain string, or of anything else. */
function messageOf(error: unknown): string {
  if (typeof error === 'string') {
    return error
  }
  if (typeof error === 'object' && error !== null && 'message' in error) {
    return String(error.message)
  }
  return 'dclean failed with an unknown error'
}

/**
 * What failed: `network` (no answer), `session` (401, a missing or old token), `host` (403, a
 * foreign Host header), `bad-request` (400), `not-found` (404, an unknown command), or `server`
 * (the operation failed).
 */
export type ApiErrorKind = 'network' | 'session' | 'host' | 'bad-request' | 'not-found' | 'server'

/** A failed call of the client. It is an `Error`, with the kind, the HTTP status, and the command. */
export class ApiError extends Error {
  override name = 'ApiError'
  readonly kind: ApiErrorKind
  /** The HTTP status, or null for Tauri and for a request that got no answer. */
  readonly status: number | null
  readonly command: string

  constructor(init: {
    kind: ApiErrorKind
    message: string
    command: string
    status?: number | null
    cause?: unknown
  }) {
    super(init.message, { cause: init.cause })
    this.kind = init.kind
    this.status = init.status ?? null
    this.command = init.command
  }
}

function kindOf(status: number): ApiErrorKind {
  switch (status) {
    case 400:
      return 'bad-request'
    case 401:
      return 'session'
    case 403:
      return 'host'
    case 404:
      return 'not-found'
    default:
      return 'server'
  }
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
  startScan: (root: string | null) => call<null>('start_scan', { root }),
  cancelScan: () => call<null>('cancel_scan'),
  listChildren: (node: number) => call<TreeEntry[]>('list_children', { node }),
  nodePath: (node: number) => call<PathCrumb[]>('node_path', { node }),
  entryAt: (path: string) => call<TreeEntry>('entry_at', { path }),
  /** Shows a scan result in the file manager; it runs no file. */
  revealPath: (path: string) => call<null>('reveal_path', { path }),
  listCandidates: () => call<Candidate[]>('list_candidates'),
  listCaches: () => call<Candidate[]>('list_caches'),
  measureSelection: (paths: string[]) => call<SelectionSize>('measure_selection', { paths }),
  listRules: () => call<RuleView[]>('list_rules'),
  clean: (paths: string[], method: Method) => call<CleanResult[]>('clean', { paths, method }),
  runCleanCommand: (path: string) => call<CommandOutput>('run_clean_command', { path }),
  startJobs: (items: JobRequest[]) => call<Job[]>('start_jobs', { items }),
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
  mcpStats: () => call<McpStats>('mcp_stats'),
  /** The newest `limit` MCP tool calls, newest first. */
  mcpCalls: (limit = 100) => call<McpCall[]>('mcp_calls', { limit }),
  listFolders: (path: string | null) => call<FolderList>('list_folders', { path }),
  scanRoots: () => call<ScanRoot[]>('scan_roots'),
  addScanRoot: (path: string) => call<ScanRoot[]>('add_scan_root', { path }),
  removeScanRoot: (path: string) => call<ScanRoot[]>('remove_scan_root', { path }),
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
  onDuplicatesProgress: (callback: (progress: DuplicatesProgress) => void) =>
    subscribe('duplicates_progress', callback),
  onAppsEvent: <K extends 'apps_started' | 'apps_found' | 'apps_progress' | 'apps_ended'>(
    type: K,
    callback: (data: EventData<K>) => void,
  ) => subscribe(type, callback),
}

export type Api = typeof api
