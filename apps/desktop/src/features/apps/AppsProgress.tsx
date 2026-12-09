import type { AppsEnded } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { AppWindow } from 'lucide-react'
import { useEffect, useState } from 'react'

import { EmptyState } from '@/components/data'
import { formatCount } from '@/lib/format'

import type { AppsRun } from './apps-run'
import { partialNextStep, reasonText } from './plan'

/** The seconds since `since`, again each second. */
function useSeconds(since: number): number {
  const [now, setNow] = useState(Date.now)
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(timer)
  }, [])
  return Math.max(0, Math.floor((now - since) / 1000))
}

/** What the running read of the apps does: the app read, the apps done of the total, and the time. */
function Running({ run }: { run: AppsRun }) {
  const seconds = useSeconds(run.startedAt)
  const { progress } = run
  const total = progress?.total ?? run.apps.length
  return (
    <div
      role="status"
      className="flex min-w-0 flex-wrap items-center gap-x-2 text-muted-foreground"
    >
      {progress === null ? (
        <span className="truncate">Reading {run.folders.join(', ') || 'the app folders'}</span>
      ) : (
        <span className="truncate">
          Measured <span className="text-foreground">{progress.current}</span>
        </span>
      )}
      <span>
        <span className="measured text-foreground">{formatCount(progress?.done ?? 0)}</span> of{' '}
        <span className="measured text-foreground">{formatCount(total)}</span> apps,{' '}
        <span className="measured">{seconds} s</span>
      </span>
      <progress
        aria-label="Apps measured"
        className="h-1 w-40 accent-info"
        max={Math.max(total, 1)}
        value={progress?.done ?? 0}
      />
    </div>
  )
}

/**
 * One quiet line after a read with incomplete sizes, with a filter that shows only those apps, and
 * one line for each folder that makes several sizes incomplete. An incomplete size is a fact, not
 * a risk, so the lines use no warning color.
 */
function Incomplete({ ended, onShow }: { ended: AppsEnded; onShow: () => void }) {
  const sizes = ended.partial === 1 ? '1 size is' : `${formatCount(ended.partial)} sizes are`
  return (
    <div role="status" className="grid gap-0.5 text-muted-foreground">
      <p className="flex flex-wrap items-center gap-x-2">
        <span>
          {sizes} incomplete: dclean could not read a folder, so ≥ marks a size that can be larger.
        </span>
        <Button variant="ghost" size="xs" onClick={onShow}>
          Show only these
        </Button>
      </p>
      {ended.unreadable.map((folder) => (
        <p key={folder.path} className="text-xs">
          <span className="font-mono text-foreground/80">{folder.path}</span> cannot be read (
          {reasonText(folder.reason)}) for {formatCount(folder.apps)} apps.{' '}
          {partialNextStep(folder.reason)}
        </p>
      ))}
    </div>
  )
}

/** The progress of the read of the apps while it runs, and its incomplete sizes after it ends. */
export function AppsProgress({
  run,
  onShowIncomplete,
}: {
  run: AppsRun
  /** Shows only the apps whose size is incomplete. */
  onShowIncomplete: () => void
}) {
  if (run.ended === null) {
    return <Running run={run} />
  }
  return run.ended.partial > 0 ? <Incomplete ended={run.ended} onShow={onShowIncomplete} /> : null
}

/** The place of the plan before an app is open, or the list of apps when the run found none. */
export function NoApp({ found }: { found: boolean }) {
  return (
    <Card className="p-0">
      <EmptyState icon={AppWindow} title={found ? 'Pick an app' : 'No apps found'}>
        {found
          ? 'Open an app to see what an uninstall moves to the Trash.'
          : 'dclean found no app bundles or desktop entries in the usual app folders.'}
      </EmptyState>
    </Card>
  )
}
