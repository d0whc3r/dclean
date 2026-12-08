import type { AppState, ScanProgress } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Link } from '@tanstack/react-router'
import { RefreshCw } from 'lucide-react'

import { formatBytes, formatCount } from '@/lib/format'
import { useCancelScan, useStartScan } from '@/lib/scan-actions'

import { DiskMeter } from './DiskMeter'
import { JobsPanel } from './JobsPanel'
import { ScopeDialog } from './ScopeDialog'

function ScanStatus({
  state,
  progress,
  onStop,
}: {
  state: AppState
  progress: ScanProgress | null
  onStop: () => void
}) {
  if (state.scanning) {
    return (
      <div className="flex min-w-0 items-center gap-2">
        <span>Scanning</span>
        <span className="measured">{formatCount(progress?.entries ?? 0)}</span>
        <span>entries,</span>
        <span className="measured">{formatBytes(progress?.bytes ?? 0)}</span>
        <div aria-hidden="true" className="h-1 w-40 overflow-hidden rounded-sm bg-border">
          <div className="h-full w-2/5 animate-sweep bg-info" />
        </div>
        <Button variant="ghost" size="sm" onClick={onStop}>
          Stop
        </Button>
      </div>
    )
  }
  if (state.error !== null) {
    return <span className="truncate text-destructive">The scan stopped: {state.error}</span>
  }
  if (state.summary === null) {
    return <span>No scan yet</span>
  }
  return (
    <span>
      <span className="measured">{formatCount(state.summary.entries)}</span> entries scanned,{' '}
      <span className="measured">{formatCount(state.summary.unreadable)}</span> unreadable
      {state.summary.unreadable > 0 && ', so the totals are incomplete'}
    </span>
  )
}

/** The top bar: the wordmark, the scan root, the scan status, and Rescan. */
export function TopBar({ state, progress }: { state: AppState; progress: ScanProgress | null }) {
  const start = useStartScan()
  const cancel = useCancelScan()

  return (
    <header className="flex h-14 items-center gap-4 border-b bg-muted px-6">
      <Link
        to="/"
        aria-label="dclean overview"
        className="text-lg font-medium tracking-[-0.03em] text-foreground no-underline"
      >
        dclean
      </Link>
      <ScopeDialog root={state.root} onScan={(root) => start.mutate(root)} />
      <div role="status" aria-live="polite" className="min-w-0 text-muted-foreground max-md:hidden">
        <ScanStatus state={state} progress={progress} onStop={() => cancel.mutate()} />
      </div>
      <div className="ms-auto flex items-center gap-2">
        <DiskMeter state={state} />
        <JobsPanel />
        <Button
          variant="outline"
          size="sm"
          disabled={state.scanning || start.isPending}
          onClick={() => start.mutate(state.root)}
        >
          <RefreshCw aria-hidden="true" />
          Rescan
        </Button>
      </div>
    </header>
  )
}
