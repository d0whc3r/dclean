import type { Scope, Source } from '@dclean/api'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@dclean/ui/components/select'
import { Toggle } from '@dclean/ui/components/toggle'

import { MIN_SIZES } from '@/features/cleanup/filters'

import { SCOPE_LABEL, SOURCE_LABEL, type AppFilter } from './filters'

const SCOPES: readonly Scope[] = ['user', 'root', 'system']
const KINDS = [
  { value: '', label: 'All kinds' },
  ...(
    ['bundle', 'brew', 'desktop', 'deb', 'rpm', 'pacman', 'flatpak', 'snap', 'appimage'] as const
  ).map((value) => ({
    value,
    label: SOURCE_LABEL[value],
  })),
] satisfies { value: Source | ''; label: string }[]

/** The scope chips, the kind, and the minimum size of the Apps table. */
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
    <div className="flex flex-wrap items-center gap-2">
      <div role="group" aria-label="Scope" className="inline-flex gap-1">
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
      <Select
        items={KINDS}
        value={filter.kind}
        onValueChange={(kind) => {
          const picked = KINDS.find((option) => option.value === kind)
          if (picked !== undefined) {
            onChange({ ...filter, kind: picked.value })
          }
        }}
      >
        <SelectTrigger aria-label="Kind" size="sm">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {KINDS.map((option) => (
            <SelectItem key={option.value} value={option.value}>
              {option.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <Select
        items={MIN_SIZES.map((size) => ({ value: size.bytes, label: size.label }))}
        value={filter.minBytes}
        onValueChange={(bytes) => onChange({ ...filter, minBytes: bytes ?? 0 })}
      >
        <SelectTrigger aria-label="Minimum size" size="sm">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {MIN_SIZES.map((size) => (
            <SelectItem key={size.bytes} value={size.bytes}>
              {size.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  )
}
