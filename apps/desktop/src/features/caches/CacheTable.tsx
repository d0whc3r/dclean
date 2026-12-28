import type { Candidate } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { RefreshCw } from 'lucide-react'
import { useMemo, useState } from 'react'

import { DataTable } from '@/components/data-table/DataTable'
import { TableToolbar } from '@/components/data-table/TableToolbar'
import { useDataTable } from '@/components/data-table/useDataTable'
import { Boundary } from '@/components/Failure'

import { cacheColumns, type CacheActions } from './cache-columns'
import { RemoveItemDialog } from './RemoveItemDialog'

const SORT_BY_SIZE = [{ id: 'size', desc: true }]

interface CacheTableProps extends Omit<CacheActions, 'onRemoveItems'> {
  caches: Candidate[]
  /** The path that a link opened, such as a row action of the Explorer. */
  current: string | null
  /** True while the caches are measured again. */
  refreshing: boolean
  /** Keeps the rows in place until it changes; see `useDataTable`. */
  keepKey: string | null
  onRefresh: () => void
}

const PINNING = { start: [], end: ['action'] }

/** The tool caches that exist on this machine, largest first, with a search and a column menu. */
export function CacheTable({
  caches,
  current,
  busy,
  refreshing,
  keepKey,
  onRefresh,
  onTrash,
  onRun,
  onExplore,
}: CacheTableProps) {
  'use no memo'
  const [removing, setRemoving] = useState<Candidate | null>(null)
  const columns = useMemo(
    () => cacheColumns({ busy, onTrash, onRun, onExplore, onRemoveItems: setRemoving }),
    [busy, onTrash, onRun, onExplore],
  )
  const model = useDataTable({
    id: 'caches',
    rows: caches,
    columns,
    getRowId: (cache) => cache.path,
    initialSort: SORT_BY_SIZE,
    pinning: PINNING,
    keepKey,
  })
  return (
    <Boundary>
      <div className="grid grid-cols-[minmax(0,1fr)] gap-3">
        <TableToolbar model={model} label="Filter by cache, path, or command">
          <Button variant="outline" size="sm" disabled={refreshing} onClick={onRefresh}>
            <RefreshCw
              aria-hidden="true"
              className={refreshing ? 'motion-safe:animate-spin' : undefined}
            />
            Refresh
          </Button>
        </TableToolbar>
        <DataTable label="Tool caches" model={model} rowHeight={56} current={current} />
      </div>
      {removing !== null && (
        <RemoveItemDialog cache={removing} open onClose={() => setRemoving(null)} />
      )}
    </Boundary>
  )
}
