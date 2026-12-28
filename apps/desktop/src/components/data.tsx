import { cn } from '@dclean/ui/lib/utils'
import type { LucideIcon } from 'lucide-react'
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

/** A rule or ecosystem name with its colour swatch, on one line: a cell narrower than the name cuts it. */
export function RuleCell({
  ecosystem,
  children,
}: {
  ecosystem: string | null
  children?: React.ReactNode
}) {
  const name = children ?? ecoName(ecosystem)
  return (
    <span className="inline-flex max-w-full items-center gap-2 whitespace-nowrap">
      <Swatch color={ecoColor(ecosystem)} />
      <span className="min-w-0 truncate" title={typeof name === 'string' ? name : undefined}>
        {name}
      </span>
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
const ON_FOCUS = 'group-has-focus-visible/row:inline group-has-focus-visible/row:whitespace-normal'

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
 * the keyboard focus is in the row, and a click never makes the row taller; `focusable` lets a row without a control take that focus. A `prefix`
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
      className="flex min-w-0 font-mono text-[0.9em] text-foreground/80 group-has-focus-visible/row:block group-has-focus-visible/row:wrap-anywhere"
    >
      {/* The start shrinks to its ellipsis, never to a lone letter; the last two names shorten
          only in a cell narrower than they are. */}
      <span className={cn('truncate', head === '' ? 'min-w-0' : 'min-w-[3ch]', ON_FOCUS)}>
        <Dimmed text={head} dim={Math.min(shared, head.length)} />
      </span>
      <span
        className={cn(
          'flex min-w-0 shrink-0 whitespace-nowrap',
          head === '' ? 'max-w-full' : 'max-w-[calc(100%-3ch)]',
          ON_FOCUS,
        )}
      >
        <span className="min-w-0 truncate group-has-focus-visible/row:inline">
          <Dimmed text={dir} dim={Math.min(Math.max(shared - head.length, 0), dir.length)} />
        </span>
        <b className="shrink-0 font-medium text-foreground">{name}</b>
      </span>
    </span>
  )
}

/** A block for an empty, loading, or failed state of a view. */
export function StateBlock({ className, ...props }: React.ComponentProps<'div'>) {
  return <div className={cn('grid justify-items-start gap-3 px-6 py-10', className)} {...props} />
}

/**
 * The state of a list or a view with nothing to show: an icon, what is missing, one sentence on
 * why or what to do, and the action that helps, such as Clear filters.
 */
export function EmptyState({
  icon: Icon,
  title,
  children,
  action,
  className,
}: {
  icon: LucideIcon
  title: string
  children: React.ReactNode
  action?: React.ReactNode
  className?: string
}) {
  return (
    <StateBlock className={cn('justify-items-center gap-2 py-12 text-center', className)}>
      <span className="mb-1 grid size-10 place-items-center rounded-lg border bg-muted/50 text-muted-foreground">
        <Icon aria-hidden="true" className="size-5" />
      </span>
      <h2 className="text-lg">{title}</h2>
      <p className="max-w-prose text-balance text-muted-foreground">{children}</p>
      {action !== undefined && (
        <div className="mt-2 flex flex-wrap justify-center gap-2">{action}</div>
      )}
    </StateBlock>
  )
}
