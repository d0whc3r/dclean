import type { RuleView } from '@dclean/api'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@dclean/ui/components/select'

import { ecoName } from '@/lib/ecosystems'

import { ORIGIN_LABEL, type RuleFilter } from './filters'

interface Option<T extends string = string> {
  value: T
  label: string
}

function FilterSelect<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string
  value: T
  options: readonly Option<T>[]
  onChange: (value: T) => void
}) {
  return (
    <Select
      items={options}
      value={value}
      onValueChange={(next) => {
        const picked = options.find((option) => option.value === next)
        if (picked !== undefined) {
          onChange(picked.value)
        }
      }}
    >
      <SelectTrigger aria-label={label} size="sm">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {options.map((option) => (
          <SelectItem key={option.value} value={option.value}>
            {option.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}

const KINDS: Option<RuleFilter['kind']>[] = [
  { value: '', label: 'All kinds' },
  { value: 'project', label: 'Project' },
  { value: 'cache', label: 'Tool cache' },
]
const ORIGINS: Option<RuleFilter['origin']>[] = [
  { value: '', label: 'All origins' },
  ...(['builtin', 'override', 'custom', 'proposed', 'package', 'external'] as const).map(
    (value) => ({
      value,
      label: ORIGIN_LABEL[value],
    }),
  ),
]
const SAFETIES: Option<RuleFilter['safety']>[] = [
  { value: '', label: 'All safety levels' },
  { value: 'safe', label: 'Safe' },
  { value: 'caution', label: 'Caution' },
  { value: 'dangerous', label: 'Dangerous' },
]
const STATES: Option<RuleFilter['state']>[] = [
  { value: '', label: 'On and off' },
  { value: 'on', label: 'On' },
  { value: 'off', label: 'Off' },
]

/** The filters of the rules: kind, origin, ecosystem, safety, and on or off. */
export function RuleFilters({
  rules,
  filter,
  onChange,
}: {
  rules: RuleView[]
  filter: RuleFilter
  onChange: (filter: RuleFilter) => void
}) {
  const ecosystems: Option[] = [
    { value: '', label: 'All ecosystems' },
    ...[...new Set(rules.map((rule) => rule.ecosystem))]
      .toSorted()
      .map((value) => ({ value, label: ecoName(value) })),
  ]
  const set = (patch: Partial<RuleFilter>) => onChange({ ...filter, ...patch })
  return (
    <div className="flex flex-wrap items-center gap-2">
      <FilterSelect
        label="Rule kind"
        value={filter.kind}
        options={KINDS}
        onChange={(kind) => set({ kind })}
      />
      <FilterSelect
        label="Origin"
        value={filter.origin}
        options={ORIGINS}
        onChange={(origin) => set({ origin })}
      />
      <FilterSelect
        label="Ecosystem"
        value={filter.ecosystem}
        options={ecosystems}
        onChange={(ecosystem) => set({ ecosystem })}
      />
      <FilterSelect
        label="Safety"
        value={filter.safety}
        options={SAFETIES}
        onChange={(safety) => set({ safety })}
      />
      <FilterSelect
        label="On or off"
        value={filter.state}
        options={STATES}
        onChange={(state) => set({ state })}
      />
    </div>
  )
}
