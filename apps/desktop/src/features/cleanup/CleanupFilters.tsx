import { SafetyToggle, type Safety } from '@dclean/ui/patterns/safety'

import { countLive } from '@/components/data-table/kept-rows'
import { FilterBar, FilterItem } from '@/components/filters/FilterBar'
import { FilterSelect } from '@/components/filters/FilterSelect'
import { ecoName } from '@/lib/ecosystems'
import { formatCount } from '@/lib/format'

import { CleanupToolbarActions, type CleanupToolbarActionsProps } from './CleanupToolbarActions'
import { DEFAULT_SAFETY, FILTER_COLUMN, MIN_SIZES } from './filters'

const LEVELS: readonly Safety[] = ['safe', 'caution', 'dangerous']
const SIZES = MIN_SIZES.map((size) => ({ value: size.bytes, label: size.label }))

export interface CleanupFiltersProps extends CleanupToolbarActionsProps {
  /** Puts every filter back to its default. */
  onClearAll: () => void
}

/**
 * The filters of the cleanup table: the search is its global filter; safety, ecosystem, and
 * minimum size are column filters. Also renders grouping, selection presets, and inspector toggle.
 */
export function CleanupFilters(props: CleanupFiltersProps) {
  'use no memo'
  const { table, kept } = props.model
  const safety = table.getColumn(FILTER_COLUMN.safety)
  const ecosystem = table.getColumn(FILTER_COLUMN.ecosystem)
  const minBytes = table.getColumn(FILTER_COLUMN.minBytes)
  const chosen = safety?.getFilterValue()
  const levels: readonly Safety[] = Array.isArray(chosen)
    ? LEVELS.filter((level) => chosen.includes(level))
    : LEVELS
  const safetyActive = levels.join() !== DEFAULT_SAFETY.join()
  const counts = safety?.getFacetedUniqueValues() ?? new Map<unknown, number>()
  const ecosystemValue = ecosystem?.getFilterValue()
  const ecosystemChosen = typeof ecosystemValue === 'string' ? ecosystemValue : ''
  // The chosen ecosystem stays an option when the other filters hide all its rows.
  const ecosystems = [
    ...new Set([...(ecosystem?.getFacetedUniqueValues().keys() ?? []), ecosystemChosen]),
  ]
    .filter((value): value is string => typeof value === 'string' && value !== '')
    .toSorted()
  const minValue = minBytes?.getFilterValue()
  const minChosen = typeof minValue === 'number' ? minValue : 0

  function toggle(level: Safety) {
    safety?.setFilterValue(
      levels.includes(level) ? levels.filter((item) => item !== level) : [...levels, level],
    )
  }

  return (
    <>
      <h1 className="sr-only">Cleanup</h1>
      <FilterBar
        label="Filter by path or project"
        query={typeof table.state.globalFilter === 'string' ? table.state.globalFilter : ''}
        onQuery={(query) => table.setGlobalFilter(query)}
        active={safetyActive || ecosystemChosen !== '' || minChosen !== 0}
        onClearAll={props.onClearAll}
        shown={countLive(table.getFilteredRowModel().rows, kept.gone)}
        total={countLive(table.getCoreRowModel().rows, kept.gone)}
        actions={<CleanupToolbarActions {...props} />}
      >
        <FilterItem
          label="Safety"
          active={safetyActive}
          onClear={() => safety?.setFilterValue(DEFAULT_SAFETY)}
        >
          <div role="group" aria-label="Safety" className="inline-flex gap-1 pe-7">
            {LEVELS.map((level) => (
              <SafetyToggle
                key={level}
                safety={level}
                size="sm"
                pressed={levels.includes(level)}
                onPressedChange={() => toggle(level)}
              >
                <span className="min-w-[4ch] text-end measured">
                  {formatCount(counts.get(level) ?? 0)}
                </span>
              </SafetyToggle>
            ))}
          </div>
        </FilterItem>
        <FilterSelect
          label="Ecosystem"
          value={ecosystemChosen}
          clearValue=""
          options={[
            { value: '', label: 'All ecosystems' },
            ...ecosystems.map((value) => ({ value, label: ecoName(value) })),
          ]}
          onChange={(value) => ecosystem?.setFilterValue(value)}
        />
        <FilterSelect
          label="Minimum size"
          value={minChosen}
          clearValue={0}
          options={SIZES}
          onChange={(value) => minBytes?.setFilterValue(value === 0 ? undefined : value)}
        />
      </FilterBar>
    </>
  )
}
