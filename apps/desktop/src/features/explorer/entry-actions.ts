import type { Candidate, JobAction } from '@dclean/api'
import {
  Copy,
  ExternalLink,
  EyeOff,
  FilePlus,
  Files,
  FolderOpen,
  FolderSearch,
  ListFilter,
  type LucideIcon,
  Package,
  ScanSearch,
  Shield,
  SquareTerminal,
  Trash2,
} from 'lucide-react'

import { projectsOf } from '@/features/cleanup/clean-actions'
import { xcodeRefusal } from '@/features/cleanup/grouping'
import { formatCount, splitPath } from '@/lib/format'

import { actionable, type EntryInfo } from './findings'

/** One action on an entry of the Explorer, for its menu and its details panel. */
export interface EntryAction {
  label: string
  icon: LucideIcon
  /** The actions on the findings come first, then the section link, the folder, and the removal. */
  group: 'findings' | 'link' | 'folder' | 'remove'
  run: () => void
  /** Why the action is off; undefined when it is on. */
  off?: string
  /** The main action of the entry. */
  primary?: true
}

export const READ_ONLY = 'A scan export, or the last scan while a new scan runs, is read-only'

function plural(n: number, noun: string): string {
  return `${formatCount(n)} ${noun}${n === 1 ? '' : 's'}`
}

/** "Move 2 folders to Trash" for a folder that holds findings; the bare verb for one or none. */
function verb(start: string, end: string, n: number, own: boolean): string {
  return own || n === 0 ? `${start}${end}` : `${start} ${plural(n, 'folder')}${end}`
}

/** The operations of Cleanup that the actions on findings run. */
export interface FindingOps {
  busy: boolean
  cleanItems: (items: Candidate[], action: JobAction) => void
  ignore: (items: readonly Candidate[]) => void
  protect: (items: readonly Candidate[], projects: string[]) => void
  showInCleanup: (path: string) => void
}

/** Why the clean actions of an entry are off; undefined when they are on. */
function cleanOff(info: EntryInfo, items: readonly Candidate[], busy: boolean): string | undefined {
  if (busy) {
    return 'An action is running'
  }
  if (items.length > 0) {
    return undefined
  }
  const own = info.findings.find((candidate) => candidate.path === info.path)
  return own === undefined
    ? 'Each finding here is guarded: clean it in Cleanup'
    : (xcodeRefusal(own) ?? undefined)
}

/** Clean, Protect, Ignore, and Show in Cleanup, for an entry with findings. */
export function findingActions(info: EntryInfo, ops: FindingOps): EntryAction[] {
  if (info.findings.length === 0) {
    return []
  }
  const items = actionable(info)
  const own = info.findings.some((candidate) => candidate.path === info.path)
  const off = cleanOff(info, items, ops.busy)
  const commands = items.filter((candidate) => candidate.clean_cmd !== null)
  const projects = projectsOf(items)
  const actions: EntryAction[] = [
    {
      label: verb('Move', ' to Trash', items.length, own),
      icon: Trash2,
      group: 'findings',
      run: () => ops.cleanItems(items, 'trash'),
      off,
      primary: true,
    },
  ]
  if (commands.length > 0) {
    actions.push({
      label: own
        ? `Run ${commands[0]?.clean_cmd ?? ''}`
        : `Run ${plural(commands.length, 'clean command')}`,
      icon: SquareTerminal,
      group: 'findings',
      run: () => ops.cleanItems(commands, 'command'),
      off,
    })
  }
  if (projects.length > 0) {
    actions.push({
      label:
        projects.length === 1
          ? `Protect ${splitPath(projects[0] ?? '').name}`
          : `Protect ${plural(projects.length, 'project')}`,
      icon: Shield,
      group: 'findings',
      run: () => ops.protect(items, projects),
      off,
    })
  }
  actions.push(
    {
      label: own ? 'Ignore this folder' : verb('Ignore', '', items.length, false),
      icon: EyeOff,
      group: 'findings',
      run: () => ops.ignore(items),
      off,
    },
    {
      label: 'Show in Cleanup',
      icon: ListFilter,
      group: 'findings',
      run: () => ops.showInCleanup(info.path),
    },
  )
  return actions
}

/** Plan uninstall for an app bundle, and Show in Tool caches for a tool cache. */
export function linkActions(info: EntryInfo, go: (to: '/apps' | '/caches', path: string) => void) {
  const link = info.link
  if (link?.to === '/apps') {
    return [
      {
        label: 'Plan uninstall in Apps',
        icon: Package,
        group: 'link',
        run: () => go('/apps', link.path),
      } satisfies EntryAction,
    ]
  }
  if (link?.to === '/caches') {
    return [
      {
        label: 'Show in Tool caches',
        icon: ExternalLink,
        group: 'link',
        run: () => go('/caches', link.path),
      } satisfies EntryAction,
    ]
  }
  return []
}

/** The operations that the actions on any folder run. */
export interface FolderOps {
  open: () => void
  reveal: (path: string) => void
  copy: (path: string) => void
  newRule: (path: string) => void
  findDuplicates: (path: string) => void
  scan: (path: string) => void
  /** Why New rule or Scan wait; undefined when they are on. */
  ruleOff?: string
  scanOff?: string
}

/** Open, Reveal, Copy path, New rule, Find duplicates, and Scan only this folder. */
export function folderActions({ entry, path }: EntryInfo, ops: FolderOps): EntryAction[] {
  const any: EntryAction[] = [
    {
      label: 'Reveal in file manager',
      icon: FolderSearch,
      group: 'folder',
      run: () => ops.reveal(path),
    },
    { label: 'Copy path', icon: Copy, group: 'folder', run: () => ops.copy(path) },
  ]
  if (!entry.is_dir) {
    return any
  }
  return [
    { label: 'Open in Explorer', icon: FolderOpen, group: 'folder', run: ops.open },
    ...any,
    {
      label: 'New rule from this folder',
      icon: FilePlus,
      group: 'folder',
      run: () => ops.newRule(path),
      off: ops.ruleOff,
    },
    {
      label: 'Find duplicates here',
      icon: Files,
      group: 'folder',
      run: () => ops.findDuplicates(path),
    },
    {
      label: 'Scan only this folder',
      icon: ScanSearch,
      group: 'folder',
      run: () => ops.scan(path),
      off: ops.scanOff,
    },
  ]
}

/**
 * Move to Trash for any entry that is not itself a finding: the finding actions move a finding.
 * `confirm` asks first, because no rule vouches for the entry.
 */
export function trashAction(info: EntryInfo, confirm: (info: EntryInfo) => void): EntryAction[] {
  if (info.findings.some((candidate) => candidate.path === info.path)) {
    return []
  }
  return [
    {
      label: info.findings.length > 0 ? 'Move the whole folder to Trash…' : 'Move to Trash…',
      icon: Trash2,
      group: 'remove',
      run: () => confirm(info),
    },
  ]
}
