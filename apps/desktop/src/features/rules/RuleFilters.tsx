import type { RuleView } from '@dclean/api'

import { FilterSelect, type FilterOption } from '@/components/filters/FilterSelect'
import { ecoName } from '@/lib/ecosystems'

import { ORIGIN_LABEL, type RuleFilter } from './filters'

const KINDS: FilterOption<RuleFilter['kind']>[] = [
  { value: '', label: 'All kinds' },
  { value: 'project', label: 'Project' },
  { value: 'cache', label: 'Tool cache' },
]
const ORIGINS: FilterOption<RuleFilter['origin']>[] = [
  { value: '', label: 'All origins' },
  ...(['builtin', 'override', 'custom', 'proposed', 'package', 'external'] as const).map(
    (value) => ({
      value,
      label: ORIGIN_LABEL[value],
    }),
  ),
]
const SAFETIES: FilterOption<RuleFilter['safety']>[] = [
  { value: '', label: 'All safety levels' },
  { value: 'safe', label: 'Safe' },
  { value: 'caution', label: 'Caution' },
  { value: 'dangerous', label: 'Dangerous' },
]
const STATES: FilterOption<RuleFilter['state']>[] = [
  { value: '', label: 'On and off' },
  { value: 'on', label: 'On' },
  { value: 'off', label: 'Off' },
]

/** The filters of the rules in a `FilterBar`: kind, origin, ecosystem, safety, and on or off. */
export function RuleFilters({
  rules,
  filter,
  onChange,
}: {
  rules: RuleView[]
  filter: RuleFilter
  onChange: (filter: RuleFilter) => void
}) {
  const ecosystems: FilterOption<string>[] = [
    { value: '', label: 'All ecosystems' },
    ...[...new Set(rules.map((rule) => rule.ecosystem))]
      .toSorted()
      .map((value) => ({ value, label: ecoName(value) })),
  ]
  const set = (patch: Partial<RuleFilter>) => onChange({ ...filter, ...patch })
  return (
    <>
      <FilterSelect
        label="Rule kind"
        value={filter.kind}
        clearValue=""
        options={KINDS}
        onChange={(kind) => set({ kind })}
      />
      <FilterSelect
        label="Origin"
        value={filter.origin}
        clearValue=""
        options={ORIGINS}
        onChange={(origin) => set({ origin })}
      />
      <FilterSelect
        label="Ecosystem"
        value={filter.ecosystem}
        clearValue=""
        options={ecosystems}
        onChange={(ecosystem) => set({ ecosystem })}
      />
      <FilterSelect
        label="Safety"
        value={filter.safety}
        clearValue=""
        options={SAFETIES}
        onChange={(safety) => set({ safety })}
      />
      <FilterSelect
        label="On or off"
        value={filter.state}
        clearValue=""
        options={STATES}
        onChange={(state) => set({ state })}
      />
    </>
  )
}
