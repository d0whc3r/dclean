import type { Candidate } from '@dclean/api'
import { Checkbox } from '@dclean/ui/components/checkbox'
import { SafetyBadge } from '@dclean/ui/patterns/safety'

import { RuleCell, ShortPath } from '@/components/data'
import type { DataColumn } from '@/components/data-table/features'
import { RowJobCell } from '@/components/JobStatus'
import { sortBySafety } from '@/lib/safety'

import { AgeBadge, CandidateSize, Proof } from './CandidateCells'
import { columnFilter } from './filters'
import { GUARDED_TITLE, staleDaysFor } from './grouping'

/** The state of the newest job of the row, with Cancel. */
const jobColumn: DataColumn<Candidate> = {
  id: 'job',
  header: 'Status',
  // Above the button of the path, which covers the row, so Cancel takes the click.
  // A job is rare and short-lived, so this column hides first and floats over the path.
  meta: { label: 'Status', className: 'relative z-10', priority: 3, floats: true },
  size: 160,
  minSize: 96,
  maxSize: 400,
  enableSorting: false,
  cell: ({ row }) => <RowJobCell path={row.original.path} />,
}

function pathColumn(
  onCurrent: (path: string) => void,
  sharedPrefix: string,
  staleProjects: ReadonlyMap<string, number>,
): DataColumn<Candidate> {
  return {
    id: 'path',
    header: 'Path',
    meta: { label: 'Path', grow: true },
    // Wide enough for a project and its artifact name, so a narrower table hides columns instead.
    size: 280,
    enableResizing: false,
    enableHiding: false,
    enableGlobalFilter: true,
    accessorFn: (row) => row.path,
    sortFn: 'text',
    // A link from a rule keeps its candidates by the exact rule id.
    filterFn: columnFilter,
    cell: ({ row }) => {
      const ageDays = staleDaysFor(row.original, staleProjects)
      return (
        <button
          type="button"
          onClick={() => onCurrent(row.original.path)}
          aria-label={`Show the details of ${row.original.path}`}
          className="flex w-full cursor-pointer items-center gap-2 text-left after:absolute after:inset-0 after:content-['']"
        >
          <span className="min-w-0 flex-1">
            <ShortPath path={row.original.path} prefix={sharedPrefix} />
          </span>
          {ageDays !== null && <AgeBadge days={ageDays} />}
        </button>
      )
    },
  }
}

/** The columns of the cleanup table. Size, Rule (by ecosystem), and Safety carry the column filters. */
export function candidateColumns(
  largest: number,
  onCurrent: (path: string) => void,
  sharedPrefix: string,
  staleProjects: ReadonlyMap<string, number>,
) {
  const columns: DataColumn<Candidate>[] = [
    {
      id: 'select',
      meta: { label: 'Select', className: 'relative z-10 ps-4 pe-0' },
      size: 40,
      enableResizing: false,
      enableHiding: false,
      header: ({ table }) => (
        <Checkbox
          aria-label="Select all shown"
          // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
          checked={table.getIsAllPageRowsSelected()}
          indeterminate={table.getIsSomePageRowsSelected() && !table.getIsAllPageRowsSelected()}
          onCheckedChange={(on) => table.toggleAllPageRowsSelected(on)}
        />
      ),
      // The details carry the click, so Shift selects the range from the last row toggled.
      cell: ({ row }) => (
        <Checkbox
          aria-label={`Select ${row.original.path}`}
          // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
          checked={row.getIsSelected()}
          disabled={!row.getCanSelect()}
          title={row.getCanSelect() ? undefined : GUARDED_TITLE}
          onCheckedChange={(checked, details) =>
            row.getToggleSelectedHandler()({ target: { checked }, nativeEvent: details.event })
          }
          // Shift+click selects a range of rows, not the text between them.
          onMouseDown={(event) => {
            if (event.shiftKey) {
              event.preventDefault()
            }
          }}
        />
      ),
    },
    {
      id: 'size',
      header: 'Disk',
      meta: { label: 'Disk', className: 'flex justify-end' },
      size: 112,
      minSize: 96,
      maxSize: 240,
      accessorFn: (row) => row.size,
      sortFn: 'basic',
      sortDescFirst: true,
      filterFn: columnFilter,
      cell: ({ row }) => <CandidateSize candidate={row.original} largest={largest} />,
    },
    {
      id: 'rule',
      header: 'Rule',
      meta: { label: 'Rule', priority: 1 },
      size: 200,
      minSize: 140,
      maxSize: 400,
      accessorFn: (row) => row.rule_name,
      getUniqueValues: (row) => [row.ecosystem],
      sortFn: 'text',
      filterFn: columnFilter,
      cell: ({ row }) => (
        <>
          <RuleCell ecosystem={row.original.ecosystem}>{row.original.rule_name}</RuleCell>
          <Proof marker={row.original.marker ?? null} />
        </>
      ),
    },
    {
      id: 'safety',
      header: 'Safety',
      meta: { label: 'Safety', priority: 2 },
      size: 112,
      minSize: 96,
      maxSize: 200,
      accessorFn: (row) => row.safety,
      sortFn: sortBySafety,
      filterFn: columnFilter,
      cell: ({ row }) => <SafetyBadge safety={row.original.safety} />,
    },
    jobColumn,
    pathColumn(onCurrent, sharedPrefix, staleProjects),
  ]
  return columns
}
