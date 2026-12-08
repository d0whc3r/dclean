import { InputGroup, InputGroupAddon, InputGroupInput } from '@dclean/ui/components/input-group'

import { FilterBar, FilterItem } from '@/components/filters/FilterBar'
import { FilterSelect } from '@/components/filters/FilterSelect'
import { ecoName } from '@/lib/ecosystems'

import { EMPTY_FORM, type AnalysisForm } from './filters'

const METHODS = [
  { value: '', label: 'All actions' },
  { value: 'trash', label: 'Trash' },
  { value: 'delete', label: 'Delete' },
  { value: 'command', label: 'Clean command' },
] as const
const RESULTS = [
  { value: '', label: 'All results' },
  { value: 'ok', label: 'Succeeded' },
  { value: 'failed', label: 'Failed' },
] as const

/** A day of the date range, with its name in front. */
function Day({
  label,
  value,
  onChange,
}: {
  label: 'From' | 'To'
  value: string
  onChange: (value: string) => void
}) {
  return (
    <FilterItem label={label} active={value !== ''} onClear={() => onChange('')}>
      <InputGroup className="w-48 pe-6">
        <InputGroupAddon className="text-xs">{label}</InputGroupAddon>
        <InputGroupInput
          type="date"
          aria-label={label}
          value={value}
          onChange={(event) => onChange(event.target.value)}
        />
      </InputGroup>
    </FilterItem>
  )
}

/** The filters of the Analysis section: project, dates, action, ecosystem, rule, and result. */
export function AnalysisFilters({
  form,
  ecosystems,
  ruleIds,
  onChange,
}: {
  form: AnalysisForm
  ecosystems: string[]
  ruleIds: string[]
  onChange: (form: AnalysisForm) => void
}) {
  const set = (patch: Partial<AnalysisForm>) => onChange({ ...form, ...patch })
  const { project, ...rest } = form
  return (
    <FilterBar
      label="Filter by project folder"
      query={project}
      onQuery={(value) => set({ project: value })}
      active={Object.values(rest).some((value) => value !== '')}
      onClearAll={() => onChange(EMPTY_FORM)}
    >
      <Day label="From" value={form.from} onChange={(from) => set({ from })} />
      <Day label="To" value={form.to} onChange={(to) => set({ to })} />
      <FilterSelect
        label="Action"
        value={form.method}
        clearValue=""
        options={METHODS}
        onChange={(method) => set({ method })}
      />
      <FilterSelect
        label="Ecosystem"
        value={form.ecosystem}
        clearValue=""
        options={[
          { value: '', label: 'All ecosystems' },
          ...ecosystems.map((e) => ({ value: e, label: ecoName(e) })),
        ]}
        onChange={(ecosystem) => set({ ecosystem })}
      />
      <FilterSelect
        label="Rule"
        value={form.ruleId}
        clearValue=""
        options={[
          { value: '', label: 'All rules' },
          ...ruleIds.map((r) => ({ value: r, label: r })),
        ]}
        onChange={(ruleId) => set({ ruleId })}
      />
      <FilterSelect
        label="Result"
        value={form.result}
        clearValue=""
        options={RESULTS}
        onChange={(result) => set({ result })}
      />
    </FilterBar>
  )
}
