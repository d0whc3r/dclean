import type { RuleOrigin, RuleView, Safety } from '@dclean/api'

/** The filters of the rules table; an empty string keeps every rule. */
export interface RuleFilter {
  kind: '' | RuleView['kind']
  origin: '' | RuleOrigin
  ecosystem: string
  safety: '' | Safety
  state: '' | 'on' | 'off'
}

export const NO_FILTER: RuleFilter = { kind: '', origin: '', ecosystem: '', safety: '', state: '' }

export const ORIGIN_LABEL: Record<RuleOrigin, string> = {
  builtin: 'Built-in',
  override: 'Override',
  custom: 'Custom',
  proposed: 'Proposed',
  package: 'Package',
  external: 'External',
}

const KEYS = [
  'kind',
  'origin',
  'ecosystem',
  'safety',
  'state',
] as const satisfies readonly (keyof RuleFilter)[]

/** The value of a rule for each filter. */
const FIELDS: Record<keyof RuleFilter, (rule: RuleView) => string> = {
  kind: (rule) => rule.kind,
  origin: (rule) => rule.origin,
  ecosystem: (rule) => rule.ecosystem,
  safety: (rule) => rule.safety,
  state: (rule) => (rule.enabled ? 'on' : 'off'),
}

export function filterRules(rules: RuleView[], filter: RuleFilter): RuleView[] {
  const active = KEYS.filter((key) => filter[key] !== '')
  return rules.filter((rule) => active.every((key) => FIELDS[key](rule) === filter[key]))
}
