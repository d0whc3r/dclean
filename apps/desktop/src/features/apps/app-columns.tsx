import { Badge } from '@dclean/ui/components/badge'

import { PathText } from '@/components/data'
import type { DataColumn } from '@/components/data-table/features'
import { formatBytes } from '@/lib/format'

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
      cell: ({ row }) => (
        <button
          type="button"
          onClick={() => onOpen(row.original)}
          aria-label={`Show the uninstall plan of ${row.original.name}`}
          className="cursor-pointer text-left after:absolute after:inset-0 after:content-['']"
        >
          <span className="block text-foreground">{row.original.name}</span>
          <span className="block measured text-xs text-muted-foreground">
            {row.original.version ?? row.original.id}
          </span>
        </button>
      ),
    },
    {
      ...sizeColumn('total', 'Total', (row) => row.total),
      meta: { label: 'Total', className: 'flex justify-end measured whitespace-nowrap' },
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
      id: 'source',
      header: 'Kind',
      meta: { label: 'Kind', priority: 3 },
      size: 128,
      minSize: 96,
      maxSize: 200,
      accessorFn: (app) => SOURCE_LABEL[app.source],
      sortFn: 'text',
      enableGlobalFilter: true,
      cell: ({ row }) => SOURCE_LABEL[row.original.source],
    },
    {
      id: 'path',
      header: 'Path',
      meta: { label: 'Path', priority: 4 },
      size: 240,
      minSize: 120,
      maxSize: 600,
      accessorFn: (app) => `${app.path} ${app.id}`,
      sortFn: 'text',
      enableGlobalFilter: true,
      cell: ({ row }) => <PathText path={row.original.path} />,
    },
  ]
}
