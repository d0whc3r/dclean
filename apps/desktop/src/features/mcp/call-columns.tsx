import type { McpCall } from '@dclean/api'

import type { DataColumn } from '@/components/data-table/features'
import { formatBytes } from '@/lib/format'

import { formatTime } from './mcp-data'

export const COLUMNS: DataColumn<McpCall>[] = [
  {
    id: 'when',
    header: 'When',
    meta: { label: 'When', className: 'text-muted-foreground' },
    size: 176,
    minSize: 128,
    maxSize: 320,
    accessorFn: (call) => Date.parse(call.at),
    sortFn: 'basic',
    sortDescFirst: true,
    cell: ({ row }) => formatTime(row.original.at),
  },
  {
    id: 'tool',
    header: 'Tool',
    meta: { label: 'Tool', className: 'font-mono' },
    size: 144,
    minSize: 96,
    maxSize: 240,
    accessorFn: (call) => call.tool,
    sortFn: 'text',
    enableGlobalFilter: true,
  },
  {
    id: 'args',
    header: 'Arguments',
    meta: { label: 'Arguments', grow: true },
    size: 160,
    accessorFn: (call) => call.args,
    sortFn: 'text',
    enableGlobalFilter: true,
    enableResizing: false,
    cell: ({ row }) =>
      row.original.args === '' ? (
        <span className="text-muted-foreground">none</span>
      ) : (
        <span className="truncate font-mono text-xs" title={row.original.args}>
          {row.original.args}
        </span>
      ),
  },
  {
    id: 'result',
    header: 'Result',
    meta: { label: 'Result', priority: 1 },
    size: 224,
    minSize: 112,
    maxSize: 400,
    accessorFn: (call) => (call.ok ? 'Succeeded' : `Failed: ${call.error ?? ''}`),
    sortFn: 'text',
    enableGlobalFilter: true,
    cell: ({ row }) =>
      row.original.ok ? (
        'Succeeded'
      ) : (
        <span className="truncate text-destructive" title={row.original.error ?? undefined}>
          Failed: {row.original.error}
        </span>
      ),
  },
  {
    id: 'trashed',
    header: 'Trash',
    meta: { label: 'Moved to the Trash', className: 'flex justify-end measured', priority: 2 },
    size: 96,
    minSize: 80,
    maxSize: 200,
    accessorFn: (call) => call.trashed_bytes,
    sortFn: 'basic',
    sortDescFirst: true,
    cell: ({ row }) => formatBytes(row.original.trashed_bytes),
  },
]
