import { buttonVariants } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { Link } from '@tanstack/react-router'

import { formatBytes, formatCount, sizeParts } from '@/lib/format'

/** The reading of the overview: how much space the user can get back. */
export function Summary({
  artifactBytes,
  cacheBytes,
  folders,
}: {
  artifactBytes: number
  cacheBytes: number
  folders: number
}) {
  const reading = sizeParts(artifactBytes + cacheBytes)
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
