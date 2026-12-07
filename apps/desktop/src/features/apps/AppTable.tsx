import type { InstalledApp, Source } from '@dclean/api'
import { Card } from '@dclean/ui/components/card'
import { useMemo } from 'react'

import { PathText, StateBlock } from '@/components/data'
import { DataTable } from '@/components/data-table/DataTable'
import type { DataColumn } from '@/components/data-table/features'
import { TableToolbar } from '@/components/data-table/TableToolbar'
import { useDataTable } from '@/components/data-table/useDataTable'

const SOURCE: Record<Source, string> = {
  bundle: 'App bundle',
  desktop: 'Desktop entry',
  flatpak: 'Flatpak',
  snap: 'Snap',
}

function appColumns(onOpen: (app: InstalledApp) => void): DataColumn<InstalledApp>[] {
  return [
    {
      id: 'name',
      header: 'App',
      meta: { label: 'App', grow: true },
      size: 160,
      enableResizing: false,
      enableHiding: false,
      accessorFn: (app) => app.name,
      sortFn: 'text',
      enableGlobalFilter: true,
      cell: ({ row }) => (
        <button
          type="button"
          onClick={() => onOpen(row.original)}
          aria-label={`Show the uninstall plan of ${row.original.name}`}
          className="cursor-pointer text-left after:absolute after:inset-0 after:content-['']"
        >
          <span className="block text-foreground">{row.original.name}</span>
          {row.original.version !== null && (
            <span className="block measured text-xs text-muted-foreground">
              {row.original.version}
            </span>
          )}
        </button>
      ),
    },
    {
      id: 'source',
      header: 'Kind',
      meta: { label: 'Kind', priority: 2 },
      size: 128,
      minSize: 96,
      maxSize: 200,
      accessorFn: (app) => SOURCE[app.source],
      sortFn: 'text',
      enableGlobalFilter: true,
      cell: ({ row }) => SOURCE[row.original.source],
    },
    {
      id: 'path',
      header: 'Path',
      meta: { label: 'Path', priority: 1 },
      size: 240,
      minSize: 120,
      maxSize: 600,
      accessorFn: (app) => app.path,
      sortFn: 'text',
      enableGlobalFilter: true,
      cell: ({ row }) => <PathText path={row.original.path} />,
    },
  ]
}

const SORT_BY_NAME = [{ id: 'name', desc: false }]

/** The installed apps by name. A click on a row opens its uninstall plan. */
export function AppTable({
  apps,
  current,
  onOpen,
}: {
  apps: InstalledApp[]
  /** The path of the open app. */
  current: string | null
  onOpen: (app: InstalledApp) => void
}) {
  'use no memo'
  const columns = useMemo(() => appColumns(onOpen), [onOpen])
  const model = useDataTable({
    id: 'apps',
    rows: apps,
    columns,
    getRowId: (app) => app.path,
    initialSort: SORT_BY_NAME,
  })
  return (
    <Card className="grid gap-3 p-4">
      <TableToolbar model={model} label="Filter by name, kind, or path" />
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
