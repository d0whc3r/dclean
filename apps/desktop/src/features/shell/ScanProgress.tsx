import type { ScanPhase, ScanProgress as Progress } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'

import { PathText } from '@/components/data'
import { formatBytes, formatCount } from '@/lib/format'

const PHASES: Record<ScanPhase, string> = {
  tree: 'Reading the tree',
  matching: 'Matching the rules',
  measuring: 'Measuring the candidates',
  caches: 'Reading the global caches',
}

/** The progress of the running scan: the phase, the counts, the speed, and the current folder. */
export function ScanProgress({
  progress,
  onStop,
}: {
  progress: Progress | null
  onStop: () => void
}) {
  return (
    <div className="flex min-w-0 items-center gap-3">
      <div className="grid min-w-0 text-sm">
        <span className="truncate">
          <span className="text-foreground">{PHASES[progress?.phase ?? 'tree']}</span>:{' '}
          <span className="measured">{formatCount(progress?.entries ?? 0)}</span> entries,{' '}
          <span className="measured">{formatBytes(progress?.bytes ?? 0)}</span>,{' '}
          <span className="measured">{formatCount(progress?.entries_per_sec ?? 0)}</span> entries/s,{' '}
          <span className="measured">{((progress?.elapsed_ms ?? 0) / 1000).toFixed(1)}</span> s,{' '}
          <span className="measured">{formatCount(progress?.unreadable ?? 0)}</span> unreadable
        </span>
        {progress !== null && <PathText path={progress.current} className="truncate text-xs" />}
      </div>
      <div aria-hidden="true" className="h-1 w-24 shrink-0 overflow-hidden rounded-sm bg-border">
        <div className="h-full w-2/5 animate-sweep bg-info" />
      </div>
      <Button variant="ghost" size="sm" onClick={onStop}>
        Stop
      </Button>
    </div>
  )
}
