import {
  api,
  type DuplicatePhase,
  type DuplicatesProgress,
  type PausedDuplicates,
} from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { Pause, Play, X } from 'lucide-react'
import { useEffect, useState, type ReactNode } from 'react'

import { PathText } from '@/components/data'
import { formatBytes, formatCount, percent } from '@/lib/format'

const PHASE: Record<DuplicatePhase, string> = {
  listing: 'Listing the files',
  sizes: 'Comparing the sizes',
  hashing: 'Hashing the files that share a size',
}

/** What the search has done: `progress` is null before the first report. A paused search has no `seconds`. */
export function ProgressText({
  progress,
  seconds,
}: {
  progress: DuplicatesProgress | null
  seconds?: number
}) {
  const elapsed =
    seconds === undefined ? null : <span className="measured">{formatCount(seconds)} s</span>
  if (progress === null) {
    return <>Starting the search, {elapsed}.</>
  }
  const { phase, files, bytes, total, groups } = progress
  return (
    <>
      <b className="font-medium">{PHASE[phase]}:</b>{' '}
      {phase === 'hashing' ? (
        <>
          <span className="measured">{formatCount(files)}</span> of{' '}
          <span className="measured">{formatCount(total)}</span> reads (
          <span className="measured">{percent(files, total)}</span>),{' '}
          <span className="measured">{formatBytes(bytes)}</span> read,{' '}
          <span className="measured">{formatCount(groups)}</span> groups so far
        </>
      ) : (
        <>
          <span className="measured">{formatCount(files)}</span> files,{' '}
          <span className="measured">{formatBytes(bytes)}</span>
        </>
      )}
      {elapsed !== null && <>, {elapsed}</>}.
    </>
  )
}

function HashBar({ progress }: { progress: DuplicatesProgress | null }) {
  return (
    progress?.phase === 'hashing' &&
    progress.total > 0 && (
      <progress
        className="h-2 w-full accent-primary"
        aria-label="Files hashed"
        max={progress.total}
        value={progress.files}
      />
    )
  )
}

/** The state of a search in words, and its actions. */
function SearchHead({ state, children }: { state: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      <b className="mr-auto font-medium">{state}</b>
      {children}
    </div>
  )
}

/** The live progress of a running search, from the `duplicates_progress` events, with Pause and Cancel. */
export function FindProgress({
  onPause,
  onCancel,
  stopping,
}: {
  onPause: () => void
  onCancel: () => void
  /** A pause or a cancel is on its way. */
  stopping: boolean
}) {
  const [progress, setProgress] = useState<DuplicatesProgress | null>(null)
  const [seconds, setSeconds] = useState(0)
  useEffect(() => {
    const started = Date.now()
    const timer = setInterval(() => setSeconds(Math.floor((Date.now() - started) / 1000)), 1000)
    const stop = api.onDuplicatesProgress(setProgress)
    return () => {
      clearInterval(timer)
      stop()
    }
  }, [])
  return (
    <Card className="grid gap-2 p-4 text-sm">
      <SearchHead state="Search running">
        <Button type="button" variant="outline" size="sm" disabled={stopping} onClick={onPause}>
          <Pause aria-hidden="true" />
          Pause
        </Button>
        <Button type="button" variant="ghost" size="sm" disabled={stopping} onClick={onCancel}>
          <X aria-hidden="true" />
          Cancel
        </Button>
      </SearchHead>
      <p role="status">
        <ProgressText progress={progress} seconds={seconds} />
      </p>
      <HashBar progress={progress} />
    </Card>
  )
}

/** A paused search: what it reads, the progress so far, Resume, and Cancel. */
export function PausedSearch({
  paused,
  onResume,
  onCancel,
  busy,
}: {
  paused: PausedDuplicates
  onResume: () => void
  onCancel: () => void
  busy: boolean
}) {
  return (
    <Card className="grid gap-2 p-4 text-sm">
      <SearchHead state="Search paused">
        <Button type="button" size="sm" disabled={busy} onClick={onResume}>
          <Play aria-hidden="true" />
          Resume
        </Button>
        <Button type="button" variant="ghost" size="sm" disabled={busy} onClick={onCancel}>
          <X aria-hidden="true" />
          Cancel
        </Button>
      </SearchHead>
      <p role="status">
        <ProgressText progress={paused.progress} />
      </p>
      <HashBar progress={paused.progress} />
      <p className="text-muted-foreground">
        Reads{' '}
        {paused.roots.map((r) => (
          <PathText key={r} path={r} />
        ))}
        . Resume reads again only the files that changed since the pause. dclean keeps a paused
        search for 7 days.
      </p>
    </Card>
  )
}
