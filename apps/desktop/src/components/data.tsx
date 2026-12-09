import { cn } from '@dclean/ui/lib/utils'
import type * as React from 'react'

import { ecoColor, ecoName } from '@/lib/ecosystems'
import { middlePath, splitPath } from '@/lib/format'

export function Swatch({ color, className }: { color: string; className?: string }) {
  return (
    <span
      aria-hidden="true"
      className={cn('inline-block size-2.5 shrink-0 rounded-[2px]', className)}
      style={{ background: color }}
    />
  )
}

/** A rule or ecosystem name with its colour swatch. */
export function RuleCell({
  ecosystem,
  children,
}: {
  ecosystem: string | null
  children?: React.ReactNode
}) {
  return (
    <span className="inline-flex items-center gap-2 whitespace-nowrap">
      <Swatch color={ecoColor(ecosystem)} />
      {children ?? ecoName(ecosystem)}
    </span>
  )
}

/** A path in the mono face, with the last name in the ink colour. */
export function PathText({ path, className }: { path: string; className?: string }) {
  const { dir, name } = splitPath(path)
  return (
    <span className={cn('font-mono text-[0.9em] wrap-anywhere text-foreground/80', className)}>
      {dir}
      <b className="font-medium text-foreground">{name}</b>
    </span>
  )
}

/** The classes that show the whole path while the focus is in its table row. */
const ON_FOCUS = 'group-focus-within/row:inline group-focus-within/row:whitespace-normal'

/** `text` with its first `dim` characters dimmed. */
function Dimmed({ text, dim }: { text: string; dim: number }) {
  return (
    <>
      {dim > 0 && <span className="text-muted-foreground/60">{text.slice(0, dim)}</span>}
      {text.slice(dim)}
    </>
  )
}

/**
 * A path on one line for a table cell. A long path shortens in the middle: the start shortens and
 * the last two names stay whole. The tooltip holds the whole path, and the whole path shows while
 * the focus is in the row; `focusable` lets a row without a control take that focus. A `prefix`
 * that the rows share is dimmed.
 */
export function ShortPath({
  path,
  prefix = '',
  focusable = false,
}: {
  path: string
  prefix?: string
  focusable?: boolean
}) {
  const { head, tail } = middlePath(path)
  const { dir, name } = splitPath(tail)
  const shared = prefix.length > 0 && path.startsWith(prefix) ? prefix.length : 0
  return (
    <span
      title={path}
      // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- a row without a control needs a focus stop to show its whole path.
      tabIndex={focusable ? 0 : undefined}
      className="flex min-w-0 font-mono text-[0.9em] text-foreground/80 group-focus-within/row:block group-focus-within/row:wrap-anywhere"
    >
      <span className={cn('truncate', ON_FOCUS)}>
        <Dimmed text={head} dim={Math.min(shared, head.length)} />
      </span>
      <span className={cn('shrink-0 whitespace-nowrap', ON_FOCUS)}>
        <Dimmed text={dir} dim={Math.min(Math.max(shared - head.length, 0), dir.length)} />
        <b className="font-medium text-foreground">{name}</b>
      </span>
    </span>
  )
}

/** A block for an empty, loading, or failed state of a view. */
export function StateBlock({ className, ...props }: React.ComponentProps<'div'>) {
  return <div className={cn('grid justify-items-start gap-3 px-6 py-10', className)} {...props} />
}
