import type { Candidate } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Skeleton } from '@dclean/ui/components/skeleton'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@dclean/ui/components/table'
import { SafetyBadge } from '@dclean/ui/patterns/safety'
import { SquareTerminal, Trash2 } from 'lucide-react'

import { PathText, RuleCell, StateBlock } from '@/components/data'
import { Boundary } from '@/components/Failure'
import { formatBytes } from '@/lib/format'

/** One tool cache, with Run for its official clean command, or else Trash. */
function CacheRow({
  cache,
  busy,
  onTrash,
  onRun,
}: {
  cache: Candidate
  busy: boolean
  onTrash: () => void
  onRun: () => void
}) {
  return (
    <TableRow>
      <TableCell className="whitespace-normal">
        <RuleCell ecosystem={cache.ecosystem}>{cache.rule_name}</RuleCell>
        <span className="block text-xs text-muted-foreground">{cache.restore}</span>
      </TableCell>
      <TableCell className="text-right measured">{formatBytes(cache.size)}</TableCell>
      <TableCell>
        <SafetyBadge safety={cache.safety} />
      </TableCell>
      <TableCell className="whitespace-normal">
        <PathText path={cache.path} />
      </TableCell>
      <TableCell>
        {cache.clean_cmd === null ? (
          <span className="text-muted-foreground">Move to Trash</span>
        ) : (
          <span className="measured">{cache.clean_cmd}</span>
        )}
      </TableCell>
      <TableCell className="text-right">
        {cache.clean_cmd === null ? (
          <Button
            variant="outline"
            size="sm"
            disabled={busy}
            aria-label={`Move ${cache.path} to the Trash`}
            onClick={onTrash}
          >
            <Trash2 aria-hidden="true" />
            Trash
          </Button>
        ) : (
          <Button
            variant="outline"
            size="sm"
            disabled={busy}
            aria-label={`Run ${cache.clean_cmd}`}
            onClick={onRun}
          >
            <SquareTerminal aria-hidden="true" />
            Run
          </Button>
        )}
      </TableCell>
    </TableRow>
  )
}

/** The tool caches that exist on this machine, largest first. */
function CacheRows({
  caches,
  busy,
  onTrash,
  onRun,
}: {
  caches: Candidate[]
  busy: boolean
  onTrash: (path: string) => void
  onRun: (path: string) => void
}) {
  return (
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>Cache</TableHead>
          <TableHead className="text-right">Size</TableHead>
          <TableHead>Safety</TableHead>
          <TableHead>Path</TableHead>
          <TableHead>Clean with</TableHead>
          <TableHead className="w-px">
            <span className="sr-only">Action</span>
          </TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {caches.map((cache) => (
          <CacheRow
            key={cache.path}
            cache={cache}
            busy={busy}
            onTrash={() => onTrash(cache.path)}
            onRun={() => onRun(cache.path)}
          />
        ))}
      </TableBody>
    </Table>
  )
}

/** CacheRows in a boundary, so a failure stays in this panel. */
export function CacheTable(props: Parameters<typeof CacheRows>[0]) {
  return (
    <Boundary>
      <CacheRows {...props} />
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
