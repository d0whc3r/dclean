import { Badge } from '@dclean/ui/components/badge'

import type { DataColumn } from '@/components/data-table/features'
import { formatBytes } from '@/lib/format'

import { AppName, AppPath, AtLeast } from './AppCells'
import { SCOPE_LABEL, SOURCE_LABEL, type AppRow } from './filters'

const SCOPE_VARIANT = { user: 'outline', root: 'secondary', system: 'destructive' } as const

const SCOPE_TITLE = {
  user: 'You can move it to the Trash',
  root: 'Needs an administrator, root, or its package manager',
  system: 'Part of the OS: dclean never removes it',
} as const

/** A size, or a dash while the app is not measured or has no size of its own. */
function bytesText(bytes: number | null | undefined) {
  return bytes === undefined || bytes === null ? (
    <span className="text-muted-foreground">-</span>
  ) : (
    formatBytes(bytes)
  )
}

function sizeColumn(id: string, label: string, bytes: (row: AppRow) => number | null | undefined) {
  return {
    id,
    header: label,
    meta: { label, className: 'flex justify-end measured whitespace-nowrap', priority: 2 },
    size: 104,
    minSize: 88,
    maxSize: 200,
    accessorFn: (row) => bytes(row) ?? -1,
    sortFn: 'basic',
    sortDescFirst: true,
    cell: ({ row }) => bytesText(bytes(row.original)),
  } satisfies DataColumn<AppRow>
}

export function appColumns(onOpen: (app: AppRow) => void): DataColumn<AppRow>[] {
  return [
    {
      id: 'name',
      header: 'App',
      meta: { label: 'App', grow: true },
      size: 180,
      minSize: 120,
      maxSize: 480,
      enableHiding: false,
      accessorFn: (app) => app.name,
      sortFn: 'text',
      enableGlobalFilter: true,
      cell: ({ row }) => <AppName app={row.original} onOpen={onOpen} />,
    },
    {
      ...sizeColumn('total', 'Total', (row) => row.total),
      meta: { label: 'Total', className: 'flex justify-end measured whitespace-nowrap' },
      // The sort keeps the measured size; the mark says the real size can be larger.
      cell: ({ row }) => (
        <span className="inline-flex items-baseline gap-0.5">
          {row.original.partial !== null && <AtLeast partial={row.original.partial} />}
          {bytesText(row.original.total)}
        </span>
      ),
    },
    sizeColumn('app_bytes', 'App size', (row) => row.app_bytes),
    sizeColumn('leftover_bytes', 'Leftovers', (row) => row.leftover_bytes),
    {
      id: 'scope',
      header: 'Scope',
      meta: { label: 'Scope', priority: 1 },
      size: 96,
      minSize: 80,
      maxSize: 160,
      accessorFn: (app) => SCOPE_LABEL[app.scope],
      sortFn: 'text',
      cell: ({ row }) => (
        <Badge variant={SCOPE_VARIANT[row.original.scope]} title={SCOPE_TITLE[row.original.scope]}>
          {SCOPE_LABEL[row.original.scope]}
        </Badge>
      ),
    },
    {
      id: 'path',
      header: 'Path',
      meta: { label: 'Path', priority: 3 },
      size: 240,
      minSize: 120,
      maxSize: 600,
      // The search also finds the id and the kind, which the App cell shows.
      accessorFn: (app) => `${app.path} ${app.id} ${SOURCE_LABEL[app.source]}`,
      sortFn: 'text',
      enableGlobalFilter: true,
      cell: ({ row }) => <AppPath path={row.original.path} />,
    },
  ]
}
