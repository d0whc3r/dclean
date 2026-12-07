import { cn } from '@dclean/ui/lib/utils'
import type * as React from 'react'

import { ecoColor, ecoName } from '@/lib/ecosystems'
import { splitPath } from '@/lib/format'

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

/** A block for an empty, loading, or failed state of a view. */
export function StateBlock({ className, ...props }: React.ComponentProps<'div'>) {
  return <div className={cn('grid justify-items-start gap-3 px-6 py-10', className)} {...props} />
}
