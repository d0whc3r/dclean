import { buttonVariants } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { Link } from '@tanstack/react-router'

import { formatBytes, formatCount, sizeParts } from '@/lib/format'

/** The reading of the overview: how much space the user can get back. */
export function Summary({
  artifactBytes,
  cacheBytes,
  folders,
  activeJobs = 0,
  reclaimingBytes = 0,
  freedBytes = 0,
  trashedBytes = 0,
}: {
  artifactBytes: number
  cacheBytes: number
  folders: number
  activeJobs?: number
  reclaimingBytes?: number
  freedBytes?: number
  trashedBytes?: number
}) {
  const reading = sizeParts(artifactBytes + cacheBytes)
  const jobLabel = activeJobs === 1 ? 'job' : 'jobs'
  return (
    <Card className="grid content-start gap-4 p-4 max-xl:col-span-full">
      <h1 className="text-lg text-foreground/80">You can get back</h1>
      <p className="flex items-baseline gap-2 font-mono text-[clamp(3rem,6vw,4.5rem)] leading-none tracking-[-0.04em] tabular-nums">
        {reading.value}
        <span className="text-[0.4em] tracking-normal text-muted-foreground">{reading.unit}</span>
      </p>
      <p className="max-w-[52ch] text-foreground/80">
        <span className="measured">{formatBytes(artifactBytes)}</span> of build artifacts in{' '}
        <span className="measured">{formatCount(folders)}</span> project folders, and{' '}
        <span className="measured">{formatBytes(cacheBytes)}</span> in tool caches. Every item names
        the rule that found it and how it comes back.
      </p>
      {(activeJobs > 0 || freedBytes > 0 || trashedBytes > 0) && (
        <div className="grid gap-1 text-sm text-foreground/80" role="status">
          {activeJobs > 0 && (
            <p className="text-primary">
              {reclaimingBytes > 0 ? (
                <>
                  Reclaiming <span className="measured">{formatBytes(reclaimingBytes)}</span> right
                  now ({formatCount(activeJobs)} {jobLabel} in progress).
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
              Moved <span className="measured">{formatBytes(trashedBytes)}</span> to the Trash
              (empty the Trash to free it).
            </p>
          )}
        </div>
      )}
      <div className="flex flex-wrap gap-2">
        <Link to="/cleanup" className={buttonVariants({ variant: 'default' })}>
          Review cleanup
        </Link>
        <Link to="/caches" className={buttonVariants({ variant: 'outline' })}>
          Tool caches
        </Link>
      </div>
    </Card>
  )
}
