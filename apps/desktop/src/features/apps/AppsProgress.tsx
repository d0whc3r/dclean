import { TriangleAlert } from 'lucide-react'
import { useEffect, useState } from 'react'

import { formatCount } from '@/lib/format'

import type { AppsRun } from './apps-run'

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

const PARTIAL_SHOWN = 10

/** The first apps whose size is incomplete, with the reason. */
function Partial({ run }: { run: AppsRun }) {
  const names = new Map(run.apps.map((app) => [app.path, app.name]))
  const partial = run.sizes.filter((size) => size.partial !== null)
  return (
    <div role="status" className="grid gap-1 text-muted-foreground">
      <p className="flex items-center gap-2">
        <TriangleAlert aria-hidden="true" className="size-4 text-primary" />
        {formatCount(partial.length)} of {formatCount(run.apps.length)} apps have an incomplete
        size: dclean could not read a folder. The other sizes are complete.
      </p>
      <ul className="grid gap-0.5 ps-6 text-xs">
        {partial.slice(0, PARTIAL_SHOWN).map((size) => (
          <li key={size.path}>
            <span className="text-foreground">{names.get(size.path) ?? size.path}</span>:{' '}
            {size.partial}
          </li>
        ))}
        {partial.length > PARTIAL_SHOWN && (
          <li>and {formatCount(partial.length - PARTIAL_SHOWN)} more</li>
        )}
      </ul>
    </div>
  )
}

/** The progress of the read of the apps while it runs, and its incomplete sizes after it ends. */
export function AppsProgress({ run }: { run: AppsRun }) {
  if (run.ended === null) {
    return <Running run={run} />
  }
  return run.ended.partial > 0 ? <Partial run={run} /> : null
}
