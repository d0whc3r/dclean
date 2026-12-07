import { Card, CardAction, CardContent, CardHeader, CardTitle } from '@dclean/ui/components/card'
import type * as React from 'react'

import { Swatch } from '@/components/data'
import { formatBytes, percent } from '@/lib/format'

import type { StackPart } from './parts'

/** One stacked bar with a legend row for each part. */
export function StackPanel({
  title,
  aside,
  parts,
  withShare = false,
}: {
  title: string
  aside?: React.ReactNode
  parts: StackPart[]
  withShare?: boolean
}) {
  const total = parts.reduce((sum, part) => sum + part.bytes, 0)
  const description = parts.map((part) => `${part.label} ${formatBytes(part.bytes)}`).join(', ')

  return (
    <Card>
      <CardHeader>
        <CardTitle>{title}</CardTitle>
        <CardAction>{aside}</CardAction>
      </CardHeader>
      <CardContent>
        <div
          role="img"
          aria-label={`${title}: ${description}`}
          className="group flex h-7 gap-0.5 overflow-hidden rounded bg-muted"
        >
          {parts
            .filter((part) => part.bytes > 0)
            .map((part) => (
              <span
                key={part.label}
                title={`${part.label}: ${formatBytes(part.bytes)}`}
                style={{ flex: part.bytes, background: part.color }}
                className="min-w-0.5 transition-opacity duration-[120ms] group-hover:opacity-55 hover:opacity-100!"
              />
            ))}
        </div>
        <ul className="m-0 mt-4 grid list-none gap-2 p-0">
          {parts.map((part) => (
            <li key={part.label} className="flex items-center gap-2 text-foreground/80">
              <Swatch color={part.color} />
              {part.label}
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
      </CardContent>
    </Card>
  )
}
