import type { DiskUsage } from '@dclean/api'
import { Card, CardAction, CardContent, CardHeader, CardTitle } from '@dclean/ui/components/card'
import { Tooltip, TooltipContent, TooltipTrigger } from '@dclean/ui/components/tooltip'
import { cn } from '@dclean/ui/lib/utils'
import { useState } from 'react'
import type * as React from 'react'

import { Swatch } from '@/components/data'
import { snapshotNote } from '@/features/shell/disk-meter'
import { formatBytes, percent } from '@/lib/format'

import { PartLink } from './PartLink'
import type { StackPart } from './parts'

const SEGMENT = 'min-w-0.5 transition-opacity duration-[120ms] focus-visible:outline-2'

/** One part of the bar: a link with a tooltip when the part has a view, else a plain span. */
function Segment({
  part,
  share,
  dim,
  onActive,
}: {
  part: StackPart
  share: string
  dim: boolean
  onActive: (label: string | null) => void
}) {
  const label = `${part.label}: ${formatBytes(part.bytes)}, ${share}`
  const style = { flex: part.bytes, background: part.color }
  const events = {
    onMouseEnter: () => onActive(part.label),
    onMouseLeave: () => onActive(null),
    onFocus: () => onActive(part.label),
    onBlur: () => onActive(null),
  }
  const className = cn(SEGMENT, dim && 'opacity-55')
  if (part.target === undefined) {
    return <span title={label} style={style} className={className} {...events} />
  }
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <PartLink target={part.target} aria-label={label} style={style} className={className} />
        }
        {...events}
      />
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  )
}

/** One stacked bar with a legend row for each part. Hovering or focusing a part marks its row. */
export function StackPanel({
  title,
  aside,
  parts,
  withShare = false,
  note = null,
}: {
  title: string
  aside?: React.ReactNode
  parts: StackPart[]
  withShare?: boolean
  /** A sentence under the legend, for example why free space may not grow. */
  note?: string | null
}) {
  const [active, setActive] = useState<string | null>(null)
  const total = parts.reduce((sum, part) => sum + part.bytes, 0)

  return (
    <Card>
      <CardHeader>
        <CardTitle>{title}</CardTitle>
        <CardAction>{aside}</CardAction>
      </CardHeader>
      <CardContent>
        <div role="group" aria-label={title} className="flex h-7 gap-0.5 rounded bg-muted">
          {parts
            .filter((part) => part.bytes > 0)
            .map((part) => (
              <Segment
                key={part.label}
                part={part}
                share={percent(part.bytes, total)}
                dim={active !== null && active !== part.label}
                onActive={setActive}
              />
            ))}
        </div>
        <ul className="m-0 mt-4 grid list-none gap-2 p-0">
          {parts.map((part) => (
            <li
              key={part.label}
              className={cn(
                '-mx-1.5 flex items-center gap-2 rounded px-1.5 text-foreground/80',
                active === part.label && 'bg-muted text-foreground',
              )}
            >
              <Swatch color={part.color} />
              {part.target !== undefined && part.bytes > 0 ? (
                <PartLink
                  target={part.target}
                  className="underline-offset-4 hover:underline focus-visible:outline-2"
                >
                  {part.label}
                </PartLink>
              ) : (
                part.label
              )}
              {part.note !== undefined && (
                <span className="text-muted-foreground">{part.note}</span>
              )}
              <span className="ms-auto measured text-foreground">
                {part.bytes > 0 ? formatBytes(part.bytes) : 'none'}
              </span>
              {withShare && (
                <span className="min-w-[4ch] text-right measured text-muted-foreground">
                  {percent(part.bytes, total)}
                </span>
              )}
            </li>
          ))}
        </ul>
        {note !== null && (
          <p role="note" className="m-0 mt-3 text-xs text-muted-foreground">
            {note}
          </p>
        )}
      </CardContent>
    </Card>
  )
}

/** The Disk panel of the Overview: the volume, its parts, and why free space may not grow. */
export function DiskPanel({ disk, parts }: { disk: DiskUsage | undefined; parts: StackPart[] }) {
  return (
    <StackPanel
      title="Disk"
      withShare
      aside={
        disk !== undefined && (
          <span className="text-muted-foreground">
            <span className="measured">{disk.mount}</span>,{' '}
            <span className="measured">{formatBytes(disk.total_bytes)}</span>
          </span>
        )
      }
      parts={parts}
      note={disk === undefined ? null : snapshotNote(disk)}
    />
  )
}
