import type { Candidate } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { SquareTerminal, Trash2 } from 'lucide-react'

import { REPORT_ONLY } from '@/features/cleanup/grouping'
import { usePathJob } from '@/lib/job-queries'

import type { CacheActions } from './cache-columns'

/** Run for the official clean command of a cache, or else Trash. It waits while a job of the cache runs. */
export function CacheAction({
  cache,
  onTrash,
  onRun,
  ...props
}: { cache: Candidate } & CacheActions) {
  const { active } = usePathJob(cache.path)
  const busy = props.busy || active
  // A container engine is no folder: without its command, nothing cleans it.
  if (cache.clean_cmd === null && cache.guard?.kind === 'container_engine') {
    return null
  }
  if (cache.report_only) {
    return (
      <span className="text-muted-foreground" title={REPORT_ONLY}>
        Report only
      </span>
    )
  }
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
