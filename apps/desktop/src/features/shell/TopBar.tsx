import type { AppState, ScanProgress as Progress } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Link } from '@tanstack/react-router'
import { RefreshCw } from 'lucide-react'

import { useCancelScan, useScanStopping, useStartScan } from '@/lib/scan-actions'

import { DiskMeter } from './DiskMeter'
import { JobsPanel } from './JobsPanel'
import { ScanStatus } from './ScanProgress'
import { ScopeDialog } from './ScopeDialog'
import { ThemeSwitch } from './ThemeSwitch'

/** The top bar: the wordmark, the scan root, the scan status, the theme, and Rescan. */
export function TopBar({ state, progress }: { state: AppState; progress: Progress | null }) {
  const start = useStartScan()
  const cancel = useCancelScan()
  const stopping = useScanStopping()

  return (
    <header className="flex h-14 items-center gap-4 border-b bg-muted px-6 narrow:gap-2 narrow:px-4">
      <Link
        to="/"
        aria-label="dclean overview"
        className="text-lg font-medium tracking-[-0.03em] text-foreground no-underline"
      >
        dclean
      </Link>
      <ScopeDialog root={state.root} onScan={(root) => start.mutate(root)} />
      <div role="status" aria-live="polite" className="min-w-0 text-muted-foreground">
        <ScanStatus
          state={state}
          progress={progress}
          stopping={stopping}
          onStop={() => cancel.mutate()}
        />
      </div>
      <div className="ms-auto flex shrink-0 items-center gap-2">
        <DiskMeter state={state} />
        <JobsPanel />
        <ThemeSwitch />
        <Button
          variant="outline"
          size="sm"
          disabled={state.scanning || start.isPending}
          onClick={() => start.mutate(state.root)}
        >
          <RefreshCw aria-hidden="true" />
          <span className="narrow:sr-only">Rescan</span>
        </Button>
      </div>
    </header>
  )
}
