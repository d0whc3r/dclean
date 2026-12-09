import type { Worktree } from '@dclean/api'
import { SafetyToggle, type Safety } from '@dclean/ui/patterns/safety'

import { TableToolbar } from '@/components/data-table/TableToolbar'
import type { DataTableModel } from '@/components/data-table/useDataTable'
import { FilterItem } from '@/components/filters/FilterBar'
import { FilterSelect } from '@/components/filters/FilterSelect'
import { formatCount } from '@/lib/format'

import { STATE_LABEL } from './worktree-columns'
import { WorktreeActions } from './WorktreeActions'

const ALL: readonly Safety[] = ['safe', 'caution', 'dangerous']

/**
 * The toolbar of the worktree table: its search, the state levels with their counts, the main
 * repository, then the actions on the rows. Every
 * level shown is no filter, so Clear filters has nothing to undo.
 */
export function WorktreeFilters({ model }: { model: DataTableModel<Worktree> }) {
  'use no memo'
  const { table } = model
  const state = table.getColumn('state')
  const repo = table.getColumn('repo')
  const chosen = state?.getFilterValue()
  const shownLevels = Array.isArray(chosen) ? ALL.filter((level) => chosen.includes(level)) : ALL
  const counts = state?.getFacetedUniqueValues() ?? new Map<unknown, number>()
  const repoValue = repo?.getFilterValue()
  const repoChosen = typeof repoValue === 'string' ? repoValue : ''
  const repos = [...(repo?.getFacetedUniqueValues() ?? new Map<unknown, number>())]
    .filter((entry): entry is [string, number] => typeof entry[0] === 'string')
    .toSorted(([a], [b]) => a.localeCompare(b))

  function toggle(level: Safety) {
    const next = shownLevels.includes(level)
      ? shownLevels.filter((item) => item !== level)
      : ALL.filter((item) => item === level || shownLevels.includes(item))
    state?.setFilterValue(next.length === ALL.length ? undefined : next)
  }

  return (
    <TableToolbar
      model={model}
      label="Filter by worktree, branch, or repository"
      active={table.state.columnFilters.length > 0}
      onClearAll={() => table.resetColumnFilters(true)}
    >
      <FilterItem
        label="State"
        active={shownLevels.length < ALL.length}
        onClear={() => state?.setFilterValue(undefined)}
      >
        <div role="group" aria-label="State" className="inline-flex gap-1 pe-7">
          {ALL.map((safety) => (
            <SafetyToggle
              key={safety}
              safety={safety}
              label={STATE_LABEL[safety]}
              size="sm"
              pressed={shownLevels.includes(safety)}
              onPressedChange={() => toggle(safety)}
            >
              <span className="min-w-[2ch] text-end measured">
                {formatCount(counts.get(safety) ?? 0)}
              </span>
            </SafetyToggle>
          ))}
        </div>
      </FilterItem>
      <FilterSelect
        label="Repository"
        value={repoChosen}
        clearValue=""
        options={[
          { value: '', label: 'All repositories' },
          ...repos.map(([path, count]) => ({
            value: path,
            label: `${path.split('/').at(-1) ?? path} (${formatCount(count)})`,
          })),
        ]}
        onChange={(value) => repo?.setFilterValue(value === '' ? undefined : value)}
      />
      <WorktreeActions model={model} />
    </TableToolbar>
  )
}
