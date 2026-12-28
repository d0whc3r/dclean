import type { PlanItem } from '@dclean/api'
import { Checkbox } from '@dclean/ui/components/checkbox'

import { ShortPath } from '@/components/data'
import type { DataColumn } from '@/components/data-table/features'
import { RowJobCell } from '@/components/JobStatus'
import { formatBytes } from '@/lib/format'

import { CONFIDENCE, partialSentence } from './plan'

/** The columns of an uninstall plan. A row that needs root cannot be selected, and says why. */
export const PLAN_COLUMNS: DataColumn<PlanItem>[] = [
  {
    id: 'select',
    meta: { label: 'Select', className: 'ps-4 pe-0' },
    size: 40,
    enableResizing: false,
    enableHiding: false,
    header: ({ table }) => (
      <Checkbox
        aria-label="Select all that dclean can move"
        // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
        checked={table.getIsAllRowsSelected()}
        indeterminate={table.getIsSomeRowsSelected()}
        onCheckedChange={(on) => table.toggleAllRowsSelected(on)}
      />
    ),
    cell: ({ row }) => (
      <Checkbox
        aria-label={`Select ${row.original.path}`}
        // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
        checked={row.getIsSelected()}
        disabled={!row.getCanSelect()}
        onCheckedChange={(on) => row.toggleSelected(on)}
      />
    ),
  },
  {
    id: 'path',
    header: 'Path',
    meta: { label: 'Path', grow: true },
    size: 160,
    enableResizing: false,
    enableHiding: false,
    accessorFn: (item) => item.path,
    sortFn: 'text',
    cell: ({ row }) => (
      <>
        <ShortPath path={row.original.path} />
        {row.original.needs_root && (
          <span className="block text-xs text-muted-foreground">
            Needs an administrator. dclean does not run root actions yet.
          </span>
        )}
        {row.original.partial != null && (
          <span className="block text-xs text-muted-foreground">
            Size is at least this: {partialSentence(row.original.partial)}
          </span>
        )}
      </>
    ),
  },
  {
    id: 'confidence',
    header: 'Match',
    meta: { label: 'Match', priority: 2 },
    size: 96,
    minSize: 80,
    maxSize: 160,
    accessorFn: (item) => CONFIDENCE[item.confidence].rank,
    sortFn: 'basic',
    cell: ({ row }) => CONFIDENCE[row.original.confidence].label,
  },
  {
    id: 'size',
    header: 'Size',
    meta: { label: 'Size', className: 'flex justify-end measured whitespace-nowrap' },
    size: 112,
    minSize: 96,
    maxSize: 200,
    accessorFn: (item) => item.size,
    sortFn: 'basic',
    sortDescFirst: true,
    cell: ({ row }) => formatBytes(row.original.size),
  },
  {
    id: 'job',
    header: 'Status',
    // A job is rare and short-lived, so this column hides first.
    meta: { label: 'Status', priority: 3, floats: true },
    size: 144,
    minSize: 96,
    maxSize: 400,
    enableSorting: false,
    cell: ({ row }) => <RowJobCell path={row.original.path} />,
  },
]
