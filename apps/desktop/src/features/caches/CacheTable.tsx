import type { Candidate } from '@dclean/api'
import { Skeleton } from '@dclean/ui/components/skeleton'
import { HardDrive } from 'lucide-react'
import { useMemo } from 'react'

import { EmptyState } from '@/components/data'
import { DataTable } from '@/components/data-table/DataTable'
import { TableToolbar } from '@/components/data-table/TableToolbar'
import { useDataTable } from '@/components/data-table/useDataTable'
import { Boundary } from '@/components/Failure'

import { cacheColumns, type CacheActions } from './cache-columns'

const SORT_BY_SIZE = [{ id: 'size', desc: true }]

interface CacheTableProps extends CacheActions {
  caches: Candidate[]
  /** The path that a link opened, such as a row action of the Explorer. */
  current: string | null
}

const PINNING = { start: [], end: ['action'] }

/** The tool caches that exist on this machine, largest first, with a search and a column menu. */
export function CacheTable({ caches, current, busy, onTrash, onRun, onExplore }: CacheTableProps) {
  'use no memo'
  const columns = useMemo(
    () => cacheColumns({ busy, onTrash, onRun, onExplore }),
    [busy, onTrash, onRun, onExplore],
  )
  const model = useDataTable({
    id: 'caches',
    rows: caches,
    columns,
    getRowId: (cache) => cache.path,
    initialSort: SORT_BY_SIZE,
    pinning: PINNING,
  })
  return (
    <Boundary>
      <div className="grid grid-cols-[minmax(0,1fr)] gap-3">
        <TableToolbar model={model} label="Filter by cache, path, or command" />
        <DataTable label="Tool caches" model={model} rowHeight={56} current={current} />
      </div>
    </Boundary>
  )
}

export function CachesPending() {
  return (
    <div className="grid gap-2" role="status" aria-label="Measuring the tool caches">
      <Skeleton className="h-9 w-full" />
      <Skeleton className="h-9 w-full" />
      <Skeleton className="h-9 w-full" />
    </div>
  )
}

export function NoCaches() {
  return (
    <EmptyState icon={HardDrive} title="No tool caches found">
      None of the cache folders that the rules name exist on this machine.
    </EmptyState>
  )
}
