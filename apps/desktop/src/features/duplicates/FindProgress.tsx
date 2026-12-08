import { api, type DuplicatePhase, type DuplicatesProgress } from '@dclean/api'
import { Card } from '@dclean/ui/components/card'
import { useEffect, useState } from 'react'

import { formatBytes, formatCount, percent } from '@/lib/format'

const PHASE: Record<DuplicatePhase, string> = {
  listing: 'Listing the files',
  sizes: 'Comparing the sizes',
  hashing: 'Hashing the files that share a size',
}

/** What the running search has done: `progress` is null before the first report. */
export function ProgressText({
  progress,
  seconds,
}: {
  progress: DuplicatesProgress | null
  seconds: number
}) {
  const elapsed = <span className="measured">{formatCount(seconds)} s</span>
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
          <span className="measured">{formatCount(groups)}</span> groups so far,
        </>
      ) : (
        <>
          <span className="measured">{formatCount(files)}</span> files,{' '}
          <span className="measured">{formatBytes(bytes)}</span>,
        </>
      )}{' '}
      {elapsed}.
    </>
  )
}

/** The live progress of a running search, from the `duplicates_progress` events. */
export function FindProgress() {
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
      <p role="status">
        <ProgressText progress={progress} seconds={seconds} />
      </p>
      {progress?.phase === 'hashing' && progress.total > 0 && (
        <progress
          className="h-2 w-full accent-primary"
          aria-label="Files hashed"
          max={progress.total}
          value={progress.files}
        />
      )}
    </Card>
  )
}
