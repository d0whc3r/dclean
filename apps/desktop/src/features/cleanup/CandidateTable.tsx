import type { Candidate } from '@dclean/api'
import { Checkbox } from '@dclean/ui/components/checkbox'
import { SafetyBadge } from '@dclean/ui/patterns/safety'

import { PathText, RuleCell } from '@/components/data'
import type { DataColumn } from '@/components/data-table/columns'
import { DataTable } from '@/components/data-table/DataTable'
import { Boundary } from '@/components/Failure'
import { ecoColor } from '@/lib/ecosystems'
import { formatBytes } from '@/lib/format'

const SORT_BY_SIZE = [{ id: 'size', desc: true }]

interface CandidateTableProps {
  rows: Candidate[]
  largest: number
  selected: ReadonlySet<string>
  current: string | null
  onToggle: (path: string, on: boolean) => void
  onToggleAll: (on: boolean) => void
  onCurrent: (path: string) => void
}

function Proof({ marker }: { marker: string | null }) {
  return (
    <span className="block text-xs text-muted-foreground">
      {marker === null ? (
        'tool cache'
      ) : (
        <>
          next to <span className="measured text-foreground/80">{marker}</span>
        </>
      )}
    </span>
  )
}

function SizeCell({ row, largest }: { row: Candidate; largest: number }) {
  return (
    <span className="grid justify-items-end gap-1">
      <span className="measured">{formatBytes(row.size)}</span>
      <span className="h-1 w-[72px] overflow-hidden rounded-sm bg-border">
        <span
          className="block h-full rounded-r-sm"
          style={{
            width: `${Math.max(2, (row.size / largest) * 100)}%`,
            background: ecoColor(row.ecosystem),
          }}
        />
      </span>
    </span>
  )
}

function candidateColumns(props: CandidateTableProps): DataColumn<Candidate>[] {
  const { rows, largest, selected, onToggle, onToggleAll, onCurrent } = props
  const selectedShown = rows.filter((row) => selected.has(row.path)).length
  return [
    {
      id: 'select',
      width: '2.5rem',
      minWidth: 40,
      className: 'relative z-10 ps-4 pe-0',
      header: (
        <Checkbox
          aria-label="Select all shown"
          // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
          checked={rows.length > 0 && selectedShown === rows.length}
          indeterminate={selectedShown > 0 && selectedShown < rows.length}
          onCheckedChange={onToggleAll}
        />
      ),
      cell: (row) => (
        <Checkbox
          aria-label={`Select ${row.path}`}
          // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
          checked={selected.has(row.path)}
          onCheckedChange={(checked) => onToggle(row.path, checked)}
        />
      ),
    },
    {
      id: 'size',
      header: 'Size',
      width: '7rem',
      minWidth: 112,
      className: 'flex justify-end',
      sortValue: (row) => row.size,
      cell: (row) => <SizeCell row={row} largest={largest} />,
    },
    {
      id: 'rule',
      header: 'Rule',
      width: 'minmax(10rem,14rem)',
      minWidth: 160,
      priority: 1,
      cell: (row) => (
        <>
          <RuleCell ecosystem={row.ecosystem}>{row.rule_name}</RuleCell>
          <Proof marker={row.marker} />
        </>
      ),
    },
    {
      id: 'safety',
      header: 'Safety',
      width: '7rem',
      minWidth: 112,
      priority: 2,
      cell: (row) => <SafetyBadge safety={row.safety} />,
    },
    {
      id: 'path',
      header: 'Path',
      width: 'minmax(0,1fr)',
      minWidth: 160,
      cell: (row) => (
        <button
          type="button"
          onClick={() => onCurrent(row.path)}
          aria-label={`Show the details of ${row.path}`}
          className="line-clamp-2 cursor-pointer text-left after:absolute after:inset-0 after:content-['']"
        >
          <PathText path={row.path} />
        </button>
      ),
    },
  ]
}

/** The cleanup list, in a boundary so a failure stays in this panel. Only the rows in view are in the DOM. */
export function CandidateTable(props: CandidateTableProps) {
  const { rows, selected, current } = props
  return (
    <Boundary>
      <DataTable
        label="Cleanable folders"
        rows={rows}
        columns={candidateColumns(props)}
        getRowId={(row) => row.path}
        rowHeight={56}
        initialSort={SORT_BY_SIZE}
        current={current}
        rowClassName={(row) => selected.has(row.path) && 'bg-info/15 hover:bg-info/15'}
      />
    </Boundary>
  )
}
