import { Button } from '@dclean/ui/components/button'
import { Input } from '@dclean/ui/components/input'
import type { ReactNode } from 'react'

import { ecoName } from '@/lib/ecosystems'

import { EMPTY_FORM, type AnalysisForm } from './filters'

const CONTROL =
  'h-8 rounded-lg border border-input bg-transparent px-2.5 text-sm outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 dark:bg-input/30'

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="grid gap-1 text-xs text-muted-foreground">
      {label}
      {children}
    </label>
  )
}

function Choice({
  label,
  value,
  options,
  onChange,
}: {
  label: string
  value: string
  options: { value: string; label: string }[]
  onChange: (value: string) => void
}) {
  return (
    <Field label={label}>
      <select className={CONTROL} value={value} onChange={(e) => onChange(e.target.value)}>
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
    </Field>
  )
}

const METHODS = [
  { value: '', label: 'All actions' },
  { value: 'trash', label: 'Trash' },
  { value: 'delete', label: 'Delete' },
  { value: 'command', label: 'Clean command' },
]
const RESULTS = [
  { value: '', label: 'All results' },
  { value: 'ok', label: 'Succeeded' },
  { value: 'failed', label: 'Failed' },
]

/** The filters of the Analysis section: dates, action, ecosystem, rule, result, and project. */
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
  return (
    <form
      aria-label="Analysis filters"
      className="flex flex-wrap items-end gap-3"
      onSubmit={(e) => e.preventDefault()}
    >
      <Field label="From">
        <input
          type="date"
          className={CONTROL}
          value={form.from}
          onChange={(e) => set({ from: e.target.value })}
        />
      </Field>
      <Field label="To">
        <input
          type="date"
          className={CONTROL}
          value={form.to}
          onChange={(e) => set({ to: e.target.value })}
        />
      </Field>
      <Choice
        label="Action"
        value={form.method}
        options={METHODS}
        onChange={(v) =>
          set({ method: v === 'trash' || v === 'delete' || v === 'command' ? v : '' })
        }
      />
      <Choice
        label="Ecosystem"
        value={form.ecosystem}
        options={[
          { value: '', label: 'All ecosystems' },
          ...ecosystems.map((e) => ({ value: e, label: ecoName(e) })),
        ]}
        onChange={(ecosystem) => set({ ecosystem })}
      />
      <Choice
        label="Rule"
        value={form.ruleId}
        options={[
          { value: '', label: 'All rules' },
          ...ruleIds.map((r) => ({ value: r, label: r })),
        ]}
        onChange={(ruleId) => set({ ruleId })}
      />
      <Choice
        label="Result"
        value={form.result}
        options={RESULTS}
        onChange={(v) => set({ result: v === 'ok' || v === 'failed' ? v : '' })}
      />
      <Field label="Project">
        <Input
          type="search"
          className="w-56"
          value={form.project}
          placeholder="Part of the folder"
          autoComplete="off"
          onChange={(e) => set({ project: e.target.value })}
        />
      </Field>
      <Button type="button" variant="ghost" onClick={() => onChange(EMPTY_FORM)}>
        Reset
      </Button>
    </form>
  )
}
