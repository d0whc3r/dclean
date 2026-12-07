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

import { ecoName } from '@/lib/ecosystems'
import { formatCount } from '@/lib/format'

import { MIN_SIZES, type Filters } from './filters'

const LEVELS: readonly Safety[] = ['safe', 'caution', 'dangerous']

/** The filters of the cleanup list: text, safety, ecosystem, and minimum size. */
export function CleanupFilters({
  candidates,
  filters,
  onChange,
}: {
  candidates: Candidate[]
  filters: Filters
  onChange: (filters: Filters) => void
}) {
  const ecosystems = [...new Set(candidates.map((candidate) => candidate.ecosystem))].toSorted()

  function toggle(safety: Safety) {
    const next = new Set(filters.safety)
    if (next.has(safety)) {
      next.delete(safety)
    } else {
      next.add(safety)
    }
    onChange({ ...filters, safety: next })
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
          value={filters.q}
          onChange={(event) => onChange({ ...filters, q: event.target.value })}
          placeholder="Filter by path or project"
          aria-label="Filter by path or project"
          autoComplete="off"
        />
      </InputGroup>
      <div role="group" aria-label="Safety" className="inline-flex flex-wrap gap-2">
        {LEVELS.map((safety) => (
          <SafetyToggle
            key={safety}
            safety={safety}
            pressed={filters.safety.has(safety)}
            onPressedChange={() => toggle(safety)}
          >
            <span className="measured">
              {formatCount(candidates.filter((c) => c.safety === safety).length)}
            </span>
          </SafetyToggle>
        ))}
      </div>
      <Select
        items={[
          { value: '', label: 'All ecosystems' },
          ...ecosystems.map((ecosystem) => ({ value: ecosystem, label: ecoName(ecosystem) })),
        ]}
        value={filters.ecosystem}
        onValueChange={(ecosystem) => onChange({ ...filters, ecosystem: ecosystem ?? '' })}
      >
        <SelectTrigger aria-label="Ecosystem">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="">All ecosystems</SelectItem>
          {ecosystems.map((ecosystem) => (
            <SelectItem key={ecosystem} value={ecosystem}>
              {ecoName(ecosystem)}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <Select
        items={MIN_SIZES.map((size) => ({ value: size.bytes, label: size.label }))}
        value={filters.minBytes}
        onValueChange={(minBytes) => onChange({ ...filters, minBytes: minBytes ?? 0 })}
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
    </div>
  )
}
