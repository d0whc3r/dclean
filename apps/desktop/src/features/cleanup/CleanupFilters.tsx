import type { Candidate } from '@dclean/api'
import { InputGroup, InputGroupAddon, InputGroupInput } from '@dclean/ui/components/input-group'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@dclean/ui/components/select'
import { SafetyToggle, type Safety } from '@dclean/ui/patterns/safety'
import { Search } from 'lucide-react'

import { ColumnsMenu } from '@/components/data-table/ColumnsMenu'
import type { DataTableModel } from '@/components/data-table/useDataTable'
import { ecoName } from '@/lib/ecosystems'
import { formatCount } from '@/lib/format'

import { FILTER_COLUMN, MIN_SIZES } from './filters'

const LEVELS: readonly Safety[] = ['safe', 'caution', 'dangerous']

/**
 * The filters of the cleanup table: the search is its global filter; safety, ecosystem, and
 * minimum size are column filters. The counts and the ecosystems come from the column facets.
 */
export function CleanupFilters({ model }: { model: DataTableModel<Candidate> }) {
  'use no memo'
  const { table } = model
  const safety = table.getColumn(FILTER_COLUMN.safety)
  const ecosystem = table.getColumn(FILTER_COLUMN.ecosystem)
  const minBytes = table.getColumn(FILTER_COLUMN.minBytes)
  const chosen = safety?.getFilterValue()
  const levels: readonly Safety[] = Array.isArray(chosen)
    ? LEVELS.filter((level) => chosen.includes(level))
    : LEVELS
  const counts = safety?.getFacetedUniqueValues() ?? new Map<unknown, number>()
  const ecosystems = [...(ecosystem?.getFacetedUniqueValues().keys() ?? [])]
    .filter((value): value is string => typeof value === 'string')
    .toSorted()
  const ecosystemValue = ecosystem?.getFilterValue()
  const minValue = minBytes?.getFilterValue()

  function toggle(level: Safety) {
    safety?.setFilterValue(
      levels.includes(level) ? levels.filter((item) => item !== level) : [...levels, level],
    )
  }

  return (
    <div className="flex flex-wrap items-center gap-3">
      <h1 className="sr-only">Cleanup</h1>
      <InputGroup className="w-72 max-md:w-full">
        <InputGroupAddon>
          <Search aria-hidden="true" />
        </InputGroupAddon>
        <InputGroupInput
          type="search"
          value={typeof table.state.globalFilter === 'string' ? table.state.globalFilter : ''}
          onChange={(event) => table.setGlobalFilter(event.target.value)}
          placeholder="Filter by path or project"
          aria-label="Filter by path or project"
          autoComplete="off"
        />
      </InputGroup>
      <div role="group" aria-label="Safety" className="inline-flex flex-wrap gap-2">
        {LEVELS.map((level) => (
          <SafetyToggle
            key={level}
            safety={level}
            pressed={levels.includes(level)}
            onPressedChange={() => toggle(level)}
          >
            <span className="measured">{formatCount(counts.get(level) ?? 0)}</span>
          </SafetyToggle>
        ))}
      </div>
      <Select
        items={[
          { value: '', label: 'All ecosystems' },
          ...ecosystems.map((value) => ({ value, label: ecoName(value) })),
        ]}
        value={typeof ecosystemValue === 'string' ? ecosystemValue : ''}
        onValueChange={(value) => ecosystem?.setFilterValue(value ?? '')}
      >
        <SelectTrigger aria-label="Ecosystem">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="">All ecosystems</SelectItem>
          {ecosystems.map((value) => (
            <SelectItem key={value} value={value}>
              {ecoName(value)}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <Select
        items={MIN_SIZES.map((size) => ({ value: size.bytes, label: size.label }))}
        value={typeof minValue === 'number' ? minValue : 0}
        onValueChange={(value) =>
          minBytes?.setFilterValue(value === null || value === 0 ? undefined : value)
        }
      >
        <SelectTrigger aria-label="Minimum size">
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
      <div className="ms-auto">
        <ColumnsMenu model={model} />
      </div>
    </div>
  )
}
