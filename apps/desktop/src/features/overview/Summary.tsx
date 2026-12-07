import type { TrashStatus } from '@dclean/api'
import { buttonVariants } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { Link } from '@tanstack/react-router'

import { formatBytes, formatCount, sizeParts } from '@/lib/format'

import { EmptyTrash } from './EmptyTrash'

/** The reading of the overview: how much space the user can get back. */
export function Summary({
  artifactBytes,
  cacheBytes,
  folders,
  activeJobs = 0,
  reclaimingBytes = 0,
  freedBytes = 0,
  trashedBytes = 0,
  trash,
}: {
  artifactBytes: number
  cacheBytes: number
  folders: number
  activeJobs?: number
  reclaimingBytes?: number
  freedBytes?: number
  trashedBytes?: number
  /** The Trash; `undefined` until it is measured. */
  trash?: TrashStatus
}) {
  const trashBytes = trash?.bytes ?? 0
  const reading = sizeParts(artifactBytes + cacheBytes + trashBytes)
  return (
    <Card className="grid content-start gap-4 p-4 max-xl:col-span-full">
      <h1 className="text-lg text-foreground/80">You can get back</h1>
      <p className="flex items-baseline gap-2 font-mono text-[clamp(3rem,6vw,4.5rem)] leading-none tracking-[-0.04em] tabular-nums">
        {reading.value}
        <span className="text-[0.4em] tracking-normal text-muted-foreground">{reading.unit}</span>
      </p>
      <p className="max-w-[52ch] text-foreground/80">
        <span className="measured">{formatBytes(artifactBytes)}</span> of build artifacts in{' '}
        <span className="measured">{formatCount(folders)}</span> project folders,
        {trashBytes > 0 ? ' ' : ' and '}
        <span className="measured">{formatBytes(cacheBytes)}</span> in tool caches
        {trashBytes > 0 && (
          <>
            , and <span className="measured">{formatBytes(trashBytes)}</span> in the Trash
          </>
        )}
        . Every item names the rule that found it and how it comes back.
      </p>
      <SessionStatus
        activeJobs={activeJobs}
        reclaimingBytes={reclaimingBytes}
        freedBytes={freedBytes}
        trashedBytes={trashedBytes}
      />
      <div className="flex flex-wrap gap-2">
        <Link to="/cleanup" className={buttonVariants({ variant: 'default' })}>
          Review cleanup
        </Link>
        <Link to="/caches" className={buttonVariants({ variant: 'outline' })}>
          Tool caches
        </Link>
        {trash !== undefined && <EmptyTrash trash={trash} />}
      </div>
    </Card>
  )
}

/** What the jobs of this session do and did: reclaiming now, freed, and moved to the Trash. */
function SessionStatus({
  activeJobs,
  reclaimingBytes,
  freedBytes,
  trashedBytes,
}: {
  activeJobs: number
  reclaimingBytes: number
  freedBytes: number
  trashedBytes: number
}) {
  if (activeJobs === 0 && freedBytes === 0 && trashedBytes === 0) {
    return null
  }
  const jobLabel = activeJobs === 1 ? 'job' : 'jobs'
  return (
    <div className="grid gap-1 text-sm text-foreground/80" role="status">
      {activeJobs > 0 && (
        <p className="text-primary">
          {reclaimingBytes > 0 ? (
            <>
              Reclaiming <span className="measured">{formatBytes(reclaimingBytes)}</span> right now
              ({formatCount(activeJobs)} {jobLabel} in progress).
            </>
          ) : (
            <>
              Cleaning in progress ({formatCount(activeJobs)} {jobLabel}).
            </>
          )}
        </p>
      )}
      {freedBytes > 0 && (
        <p>
          Freed <span className="measured">{formatBytes(freedBytes)}</span> this session.
        </p>
      )}
      {trashedBytes > 0 && (
        <p className="text-muted-foreground">
          Moved <span className="measured">{formatBytes(trashedBytes)}</span> to the Trash (empty
          the Trash to free it).
        </p>
      )}
    </div>
  )
}
