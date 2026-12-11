import type { Scope, Source } from '@dclean/api'
import { Toggle } from '@dclean/ui/components/toggle'

import { FilterItem } from '@/components/filters/FilterBar'
import { FilterSelect } from '@/components/filters/FilterSelect'
import { MIN_SIZES } from '@/features/cleanup/filters'

import {
  DEFAULT_APP_FILTER,
  SCOPE_LABEL,
  SCOPES,
  scopesChanged,
  SOURCE_LABEL,
  type AppFilter,
} from './filters'

const KINDS = [
  { value: '', label: 'All kinds' },
  ...(
    [
      'bundle',
      'brew',
      'desktop',
      'deb',
      'rpm',
      'pacman',
      'flatpak',
      'snap',
      'appimage',
      'registry',
    ] as const
  ).map((value) => ({
    value,
    label: SOURCE_LABEL[value],
  })),
] satisfies { value: Source | ''; label: string }[]
const SIZES = MIN_SIZES.map((size) => ({ value: size.bytes, label: size.label }))

/** The scope chips, the kind, and the minimum size of the Apps table, in its `FilterBar`. */
export function AppFilters({
  filter,
  onChange,
}: {
  filter: AppFilter
  onChange: (filter: AppFilter) => void
}) {
  const toggle = (scope: Scope) =>
    onChange({
      ...filter,
      scopes: filter.scopes.includes(scope)
        ? filter.scopes.filter((item) => item !== scope)
        : [...filter.scopes, scope],
    })
  return (
    <>
      <FilterItem
        label="Scope"
        active={scopesChanged(filter)}
        onClear={() => onChange({ ...filter, scopes: DEFAULT_APP_FILTER.scopes })}
      >
        <div role="group" aria-label="Scope" className="inline-flex gap-1 pe-7">
          {SCOPES.map((scope) => (
            <Toggle
              key={scope}
              variant="outline"
              size="sm"
              pressed={filter.scopes.includes(scope)}
              onPressedChange={() => toggle(scope)}
            >
              {scope === 'system' ? 'System (protected)' : SCOPE_LABEL[scope]}
            </Toggle>
          ))}
        </div>
      </FilterItem>
      <FilterSelect
        label="Kind"
        value={filter.kind}
        clearValue=""
        options={KINDS}
        onChange={(kind) => onChange({ ...filter, kind })}
      />
      <FilterSelect
        label="Minimum size"
        value={filter.minBytes}
        clearValue={0}
        options={SIZES}
        onChange={(minBytes) => onChange({ ...filter, minBytes })}
      />
      {filter.incomplete && (
        <FilterItem
          label="Incomplete size"
          active
          onClear={() => onChange({ ...filter, incomplete: false })}
        >
          <Toggle
            variant="outline"
            size="sm"
            pressed
            onPressedChange={() => onChange({ ...filter, incomplete: false })}
            className="pe-7"
          >
            Incomplete size
          </Toggle>
        </FilterItem>
      )}
    </>
  )
}
