import type { DiskUsage } from '@dclean/api'
import { buttonVariants } from '@dclean/ui/components/button'
import { PopoverContent, PopoverTitle } from '@dclean/ui/components/popover'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'

import { Swatch } from '@/components/data'
import { cachesQuery } from '@/features/caches/queries'
import { candidatesQuery } from '@/features/cleanup/queries'
import { diskParts } from '@/features/overview/parts'
import { formatBytes, sumSizes } from '@/lib/format'

/** Popover content for the persistent disk meter: segmented bar, breakdown, and quick links. */
export function DiskBreakdown({
  disk,
  pct,
  cleanableBytes,
  onNavigate,
}: {
  disk: DiskUsage
  pct: number
  cleanableBytes: number | undefined
  onNavigate: () => void
}) {
  // Disabled observers read the cached lists and never fetch them, so the meter starts no cache
  // walk; the real query functions stay in place for the other observers and for invalidation.
  const { data: candidates } = useQuery({ ...candidatesQuery, enabled: false })
  const { data: caches } = useQuery({ ...cachesQuery, enabled: false })
  const artifactBytes = candidates === undefined ? cleanableBytes : sumSizes(candidates)
  const cacheBytes = caches === undefined ? undefined : sumSizes(caches)
  const parts = diskParts(disk, artifactBytes ?? 0, cacheBytes ?? 0)
  return (
    <PopoverContent className="grid w-80 gap-3">
      <div className="flex items-baseline justify-between gap-2">
        <PopoverTitle>Disk</PopoverTitle>
        <span className="truncate measured text-xs text-muted-foreground" title={disk.mount}>
          {disk.mount}
        </span>
      </div>
      <div
        role="img"
        aria-label={`Disk usage ${pct}% used on ${disk.mount}`}
        className="flex h-2.5 gap-0.5 overflow-hidden rounded bg-muted"
      >
        {parts
          .filter((part) => part.bytes > 0)
          .map((part) => (
            <span
              key={part.label}
              title={`${part.label}: ${formatBytes(part.bytes)}`}
              style={{ flex: part.bytes, background: part.color }}
              className="min-w-0.5"
            />
          ))}
      </div>
      <dl className="m-0 grid gap-1.5 text-xs">
        <div className="flex items-center justify-between gap-2">
          <dt className="text-muted-foreground">Total</dt>
          <dd className="m-0 measured text-foreground">{formatBytes(disk.total_bytes)}</dd>
        </div>
        <div className="flex items-center justify-between gap-2">
          <dt className="text-muted-foreground">Used</dt>
          <dd className="m-0 measured text-foreground">
            {formatBytes(disk.used_bytes)} <span className="text-muted-foreground">({pct}%)</span>
          </dd>
        </div>
        <div className="flex items-center justify-between gap-2">
          <dt className="flex items-center gap-1.5 text-muted-foreground">
            <Swatch color="var(--color-mark-free)" />
            Free
          </dt>
          <dd className="m-0 measured text-foreground">{formatBytes(disk.free_bytes)}</dd>
        </div>
        <div className="my-1 border-t" />
        <div className="flex items-center justify-between gap-2">
          <dt className="flex items-center gap-1.5 text-muted-foreground">
            <Swatch color="var(--color-primary)" />
            Reclaimable artifacts
          </dt>
          <dd className="m-0 measured text-foreground">
            {artifactBytes === undefined ? 'Not scanned' : formatBytes(artifactBytes)}
          </dd>
        </div>
        <div className="flex items-center justify-between gap-2">
          <dt className="flex items-center gap-1.5 text-muted-foreground">
            <Swatch color="var(--color-info)" />
            Tool caches
          </dt>
          <dd className="m-0 measured text-foreground">
            {cacheBytes === undefined ? 'Not measured' : formatBytes(cacheBytes)}
          </dd>
        </div>
      </dl>
      <div className="flex items-center gap-2 border-t pt-2">
        <Link
          to="/"
          onClick={onNavigate}
          className={buttonVariants({ variant: 'outline', size: 'sm', className: 'flex-1' })}
        >
          Overview
        </Link>
        <Link
          to="/cleanup"
          onClick={onNavigate}
          className={buttonVariants({ variant: 'default', size: 'sm', className: 'flex-1' })}
        >
          Cleanup
        </Link>
      </div>
    </PopoverContent>
  )
}
