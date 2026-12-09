import type { ItemTable, Rule, RuleView, Safety } from '@dclean/api'

/** The form state of the rule editor. A list field holds one entry per line or comma. */
export interface Draft {
  kind: RuleView['kind']
  id: string
  name: string
  /** The `description` of the rule file, kept as it is: the editor has no field for it. */
  description: string
  ecosystem: string
  safety: Safety
  markers: string
  dirs: string
  paths: string
  clean_cmd: string
  /** The `docs_url` of the rule file, kept as it is: the editor has no field for it. */
  docs_url: string
  /** The `manual_cmd` of the rule file, kept as it is: the editor has no field for it. */
  manual_cmd: string
  /** The `[[rule.items]]` tables of the rule file, kept as they are: the editor has no field for them. */
  items: ItemTable[]
  restore: string
  min_age_days: number
  min_size: number
  keep_newest: number
  command_only: boolean
  enabled: boolean
}

/** What the editor does on save: a new rule, a change of a rule, or a copy under a new id. */
export type EditorMode = 'new' | 'edit' | 'copy'

export function blankDraft(): Draft {
  return {
    kind: 'project',
    id: '',
    name: '',
    description: '',
    ecosystem: '',
    safety: 'safe',
    markers: '',
    dirs: '',
    paths: '',
    clean_cmd: '',
    docs_url: '',
    manual_cmd: '',
    items: [],
    restore: '',
    min_age_days: 0,
    min_size: 0,
    keep_newest: 0,
    command_only: false,
    enabled: true,
  }
}

/** The draft of `rule`; a copy gets the id `<id>-copy` and is on. */
export function draftFromRule(rule: RuleView, mode: EditorMode): Draft {
  return {
    kind: rule.kind,
    id: mode === 'copy' ? `${rule.id}-copy` : rule.id,
    name: rule.name,
    description: rule.description ?? '',
    ecosystem: rule.ecosystem,
    safety: rule.safety,
    markers: rule.markers.join('\n'),
    dirs: rule.dirs.join('\n'),
    paths: rule.paths.join('\n'),
    clean_cmd: rule.clean_cmd ?? '',
    docs_url: rule.docs_url ?? '',
    manual_cmd: rule.manual_cmd ?? '',
    items: rule.items,
    restore: rule.restore,
    min_age_days: rule.min_age_days,
    min_size: rule.min_size,
    keep_newest: rule.keep_newest,
    command_only: rule.command_only,
    enabled: mode === 'copy' ? true : rule.enabled,
  }
}

/** The draft of a new cache rule from `rule_draft_from`. */
export function draftFromCacheRule(rule: Rule): Draft {
  return {
    ...blankDraft(),
    kind: 'cache',
    id: rule.id,
    name: rule.name,
    ecosystem: rule.ecosystem ?? '',
    safety: rule.safety,
    paths: (rule.paths ?? []).join('\n'),
    clean_cmd: rule.clean_cmd ?? '',
    restore: rule.restore ?? '',
    enabled: rule.enabled ?? true,
  }
}

/** The entries of a list field, one per line or comma, without blanks. */
export function splitList(text: string): string[] {
  return text
    .split(/[\n,]/u)
    .map((entry) => entry.trim())
    .filter((entry) => entry !== '')
}

/** The trimmed text, or `null` for a blank optional field. */
function optional(text: string): string | null {
  const trimmed = text.trim()
  return trimmed === '' ? null : trimmed
}

/** The rule of a draft: a project rule keeps markers and dirs, a cache rule keeps paths. */
export function ruleFromDraft(draft: Draft): Required<Rule> {
  const project = draft.kind === 'project'
  return {
    id: draft.id.trim(),
    name: draft.name.trim(),
    description: optional(draft.description),
    ecosystem: draft.ecosystem.trim(),
    safety: draft.safety,
    markers: project ? splitList(draft.markers) : [],
    dirs: project ? splitList(draft.dirs) : [],
    paths: project ? [] : splitList(draft.paths),
    clean_cmd: optional(draft.clean_cmd),
    docs_url: optional(draft.docs_url),
    manual_cmd: optional(draft.manual_cmd),
    items: draft.items,
    restore: draft.restore.trim(),
    enabled: draft.enabled,
    min_age_days: draft.min_age_days,
    min_size: draft.min_size,
    keep_newest: project ? 0 : draft.keep_newest,
    command_only: draft.command_only,
    disposition: null,
  }
}
