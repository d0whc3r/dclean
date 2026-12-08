import { Card } from '@dclean/ui/components/card'
import { useMemo } from 'react'

import { StateBlock } from '@/components/data'
import { DataTable } from '@/components/data-table/DataTable'
import { TableToolbar } from '@/components/data-table/TableToolbar'
import { useDataTable } from '@/components/data-table/useDataTable'
import { formatBytes, formatCount } from '@/lib/format'

import { appColumns } from './app-columns'
import { AppFilters } from './AppFilters'
import { appFilterActive, DEFAULT_APP_FILTER, type AppFilter, type AppRow } from './filters'

const SORT_BY_TOTAL = [{ id: 'total', desc: true }]

/** The installed apps, largest first. A click on a row opens its uninstall plan. */
export function AppTable({
  apps,
  measured,
  filter,
  onFilter,
  current,
  onOpen,
}: {
  /** The apps that pass `filter`. */
  apps: AppRow[]
  /** The sizes are measured. */
  measured: boolean
  filter: AppFilter
  onFilter: (filter: AppFilter) => void
  /** The path of the open app. */
  current: string | null
  onOpen: (app: AppRow) => void
}) {
  'use no memo'
  const columns = useMemo(() => appColumns(onOpen), [onOpen])
  const model = useDataTable({
    id: 'apps',
    rows: apps,
    columns,
    getRowId: (app) => app.path,
    initialSort: SORT_BY_TOTAL,
  })
  const shown = model.table.getFilteredRowModel().rows
  const total = shown.reduce((sum, row) => sum + (row.original.total ?? 0), 0)
  return (
    <Card className="grid grid-cols-[minmax(0,1fr)] gap-3 p-4">
      <TableToolbar
        model={model}
        label="Filter by name, id, kind, or path"
        active={appFilterActive(filter)}
        onClearAll={() => onFilter(DEFAULT_APP_FILTER)}
      >
        <AppFilters filter={filter} onChange={onFilter} />
      </TableToolbar>
      <p role="status" className="text-muted-foreground">
        <span className="measured text-foreground">{formatCount(shown.length)}</span>{' '}
        {shown.length === 1 ? 'app' : 'apps'},{' '}
        {measured ? (
          <span className="measured text-foreground">{formatBytes(total)}</span>
        ) : (
          'measuring the sizes'
        )}
      </p>
      <DataTable label="Installed apps" model={model} rowHeight={52} current={current} />
    </Card>
  )
}

export function NoApp({ found }: { found: boolean }) {
  return (
    <Card className="p-0">
      <StateBlock>
        <h2 className="text-lg">{found ? 'Pick an app' : 'No apps found'}</h2>
        <p className="text-muted-foreground">
          {found
            ? 'Open an app to see what an uninstall moves to the Trash.'
            : 'dclean found no app bundles or desktop entries in the usual app folders.'}
        </p>
      </StateBlock>
    </Card>
  )
}
