import type { AppState, ScanPhase, ScanProgress as Progress } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'

import { PathText } from '@/components/data'
import { formatBytes, formatCount } from '@/lib/format'

const PHASES: Record<ScanPhase, string> = {
  tree: 'Reading the tree',
  matching: 'Matching the rules',
  measuring: 'Measuring the candidates',
  caches: 'Reading the global caches',
}

/** The items done of the total in a phase after the tree; nothing in the tree phase. */
function PhaseItems({ progress }: { progress: Progress | null }) {
  if (progress === null || progress.total === 0) {
    return null
  }
  return (
    <>
      {' '}
      <span className="measured">{formatCount(progress.done)}</span> of{' '}
      <span className="measured">{formatCount(progress.total)}</span>
    </>
  )
}

/**
 * The progress of the running scan: the phase, the items done in it, the counts, the speed, and
 * the current folder. Stop shows a pending cancel until the scan ends.
 */
export function ScanProgress({
  progress,
  stopping,
  onStop,
}: {
  progress: Progress | null
  stopping: boolean
  onStop: () => void
}) {
  return (
    <div className="flex min-w-0 items-center gap-3">
      <div className="grid min-w-0 text-sm narrow:hidden">
        <span className="truncate">
          <span className="text-foreground">{PHASES[progress?.phase ?? 'tree']}</span>
          <PhaseItems progress={progress} />:{' '}
          <span className="measured">{formatCount(progress?.entries ?? 0)}</span> entries,{' '}
          <span className="measured">{formatBytes(progress?.bytes ?? 0)}</span>,{' '}
          <span className="measured">{formatCount(progress?.entries_per_sec ?? 0)}</span> entries/s,{' '}
          <span className="measured">{((progress?.elapsed_ms ?? 0) / 1000).toFixed(1)}</span> s,{' '}
          <span className="measured">{formatCount(progress?.unreadable ?? 0)}</span> unreadable
        </span>
        {progress !== null && <PathText path={progress.current} className="truncate text-xs" />}
      </div>
      <div
        aria-hidden="true"
        className="h-1 w-24 shrink-0 overflow-hidden rounded-sm bg-border narrow:hidden"
      >
        <div className="h-full w-2/5 animate-sweep bg-info" />
      </div>
      <Button variant="ghost" size="sm" disabled={stopping} onClick={onStop}>
        {stopping ? 'Stopping…' : 'Stop'}
      </Button>
    </div>
  )
}

/** The status of the scan in the top bar: its progress, its error, or what the last one read. */
export function ScanStatus({
  state,
  progress,
  stopping,
  onStop,
}: {
  state: AppState
  progress: Progress | null
  stopping: boolean
  onStop: () => void
}) {
  if (state.scanning) {
    return <ScanProgress progress={progress} stopping={stopping} onStop={onStop} />
  }
  if (state.error !== null) {
    return (
      <span className="block truncate text-destructive narrow:sr-only" title={state.error}>
        The scan stopped: {state.error}
      </span>
    )
  }
  if (state.summary === null) {
    return <span className="narrow:sr-only">No scan yet</span>
  }
  const incomplete = state.summary.unreadable > 0 ? ', so the totals are incomplete' : ''
  return (
    <span
      className="block truncate narrow:sr-only"
      title={`${formatCount(state.summary.entries)} entries scanned, ${formatCount(state.summary.unreadable)} unreadable${incomplete}`}
    >
      <span className="measured">{formatCount(state.summary.entries)}</span> entries scanned,{' '}
      <span className="measured">{formatCount(state.summary.unreadable)}</span> unreadable
      {incomplete}
    </span>
  )
}
