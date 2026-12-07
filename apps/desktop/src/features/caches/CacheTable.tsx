import type { Candidate } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Skeleton } from '@dclean/ui/components/skeleton'
import { SafetyBadge } from '@dclean/ui/patterns/safety'
import { SquareTerminal, Trash2 } from 'lucide-react'

import { PathText, RuleCell, StateBlock } from '@/components/data'
import type { DataColumn } from '@/components/data-table/columns'
import { DataTable } from '@/components/data-table/DataTable'
import { Boundary } from '@/components/Failure'
import { formatBytes } from '@/lib/format'

const SORT_BY_SIZE = [{ id: 'size', desc: true }]

interface CacheTableProps {
  caches: Candidate[]
  busy: boolean
  onTrash: (path: string) => void
  onRun: (path: string) => void
}

/** Run for the official clean command of a cache, or else Trash. */
function CacheAction({
  cache,
  busy,
  onTrash,
  onRun,
}: { cache: Candidate } & Omit<CacheTableProps, 'caches'>) {
  if (cache.clean_cmd === null) {
    return (
      <Button
        variant="outline"
        size="sm"
        disabled={busy}
        aria-label={`Move ${cache.path} to the Trash`}
        onClick={() => onTrash(cache.path)}
      >
        <Trash2 aria-hidden="true" />
        Trash
      </Button>
    )
  }
  return (
    <Button
      variant="outline"
      size="sm"
      disabled={busy}
      aria-label={`Run ${cache.clean_cmd}`}
      onClick={() => onRun(cache.path)}
    >
      <SquareTerminal aria-hidden="true" />
      Run
    </Button>
  )
}

function cacheColumns(actions: Omit<CacheTableProps, 'caches'>): DataColumn<Candidate>[] {
  return [
    {
      id: 'cache',
      header: 'Cache',
      width: 'minmax(10rem,1fr)',
      minWidth: 160,
      cell: (cache) => (
        <>
          <RuleCell ecosystem={cache.ecosystem}>{cache.rule_name}</RuleCell>
          <span className="block text-xs text-muted-foreground">{cache.restore}</span>
        </>
      ),
    },
    {
      id: 'size',
      header: 'Size',
      width: '6rem',
      minWidth: 96,
      className: 'flex justify-end measured',
      sortValue: (cache) => cache.size,
      cell: (cache) => formatBytes(cache.size),
    },
    {
      id: 'safety',
      header: 'Safety',
      width: '7rem',
      minWidth: 112,
      priority: 2,
      cell: (cache) => <SafetyBadge safety={cache.safety} />,
    },
    {
      id: 'path',
      header: 'Path',
      width: 'minmax(10rem,1.5fr)',
      minWidth: 160,
      priority: 1,
      cell: (cache) => <PathText path={cache.path} />,
    },
    {
      id: 'clean',
      header: 'Clean with',
      width: 'minmax(8rem,1fr)',
      minWidth: 128,
      priority: 3,
      cell: (cache) =>
        cache.clean_cmd === null ? (
          <span className="text-muted-foreground">Move to Trash</span>
        ) : (
          <span className="measured wrap-anywhere">{cache.clean_cmd}</span>
        ),
    },
    {
      id: 'action',
      header: <span className="sr-only">Action</span>,
      width: '6rem',
      minWidth: 96,
      className: 'flex justify-end',
      cell: (cache) => <CacheAction cache={cache} {...actions} />,
    },
  ]
}

/** The tool caches that exist on this machine, largest first, in a boundary so a failure stays in this panel. */
export function CacheTable({ caches, ...actions }: CacheTableProps) {
  return (
    <Boundary>
      <DataTable
        label="Tool caches"
        rows={caches}
        columns={cacheColumns(actions)}
        getRowId={(cache) => cache.path}
        rowHeight={56}
        initialSort={SORT_BY_SIZE}
      />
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
    <StateBlock>
      <h2 className="text-lg">No tool caches found</h2>
      <p className="text-muted-foreground">
        None of the cache folders that the rules name exist on this machine.
      </p>
    </StateBlock>
  )
}
