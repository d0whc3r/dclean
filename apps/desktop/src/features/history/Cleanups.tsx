import type { HistoryEntry } from '@dclean/api'
import { buttonVariants } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { Link } from '@tanstack/react-router'
import { History as HistoryIcon } from 'lucide-react'

import { EmptyState } from '@/components/data'
import { DataTable } from '@/components/data-table/DataTable'
import { TableToolbar } from '@/components/data-table/TableToolbar'
import { useDataTable } from '@/components/data-table/useDataTable'

import { COLUMNS } from './cleanup-columns'

const SORT_BY_TIME = [{ id: 'when', desc: true }]

function CleanupsTable({ entries }: { entries: HistoryEntry[] }) {
  'use no memo'
  const model = useDataTable({
    id: 'history',
    rows: entries,
    columns: COLUMNS,
    getRowId: (entry) => `${entry.at} ${entry.path}`,
    initialSort: SORT_BY_TIME,
  })
  return (
    <Card className="grid grid-cols-[minmax(0,1fr)] gap-3 p-4">
      <TableToolbar model={model} label="Filter by path or action" />
      <DataTable label="Cleanups" model={model} rowHeight={44} />
    </Card>
  )
}

/** The table of the recorded cleanups, or a link to Cleanup when there is none. */
export function Cleanups({ entries }: { entries: HistoryEntry[] }) {
  if (entries.length === 0) {
    return (
      <Card className="p-0">
        <EmptyState
          icon={HistoryIcon}
          title="No cleanups yet"
          action={
            <Link to="/cleanup" className={buttonVariants({ variant: 'default' })}>
              Go to cleanup
            </Link>
          }
        >
          Items you clean appear here with the space they freed.
        </EmptyState>
      </Card>
    )
  }
  return <CleanupsTable entries={entries} />
}
