import { Badge } from '@dclean/ui/components/badge'
import { Toggle } from '@dclean/ui/components/toggle'
import { cn } from '@dclean/ui/lib/utils'
import type * as React from 'react'

export type Safety = 'safe' | 'caution' | 'dangerous'

const SAFETY_LABEL: Record<Safety, string> = {
  safe: 'Safe',
  caution: 'Caution',
  dangerous: 'Dangerous',
}

const DOT = "before:size-2 before:shrink-0 before:rounded-[2px] before:content-['']"

const DOT_COLOUR: Record<Safety, string> = {
  safe: 'before:bg-success',
  caution: 'before:bg-primary',
  dangerous: 'before:bg-destructive',
}

const TINT: Record<Safety, string> = {
  safe: 'bg-success/15 border-success/40',
  caution: 'bg-primary/15 border-primary/40',
  dangerous: 'bg-destructive/15 border-destructive/40',
}

const PRESSED_TINT: Record<Safety, string> = {
  safe: 'aria-pressed:bg-success/15 aria-pressed:border-success/40',
  caution: 'aria-pressed:bg-primary/15 aria-pressed:border-primary/40',
  dangerous: 'aria-pressed:bg-destructive/15 aria-pressed:border-destructive/40',
}

/** The safety level of an item, as a badge. `children` names it otherwise, such as a worktree state. */
function SafetyBadge({
  safety,
  className,
  children,
}: {
  safety: Safety
  className?: string
  children?: React.ReactNode
}) {
  return (
    <Badge
      variant="outline"
      className={cn('gap-2 rounded-md', DOT, DOT_COLOUR[safety], TINT[safety], className)}
    >
      {children ?? SAFETY_LABEL[safety]}
    </Badge>
  )
}

/** A filter toggle for a safety level. */
function SafetyToggle({
  safety,
  label,
  className,
  children,
  ...props
}: React.ComponentProps<typeof Toggle> & {
  safety: Safety
  /** The word on the toggle, when the level has a name of its own in a list, such as `Can go`. */
  label?: string
}) {
  return (
    <Toggle
      variant="outline"
      className={cn(
        'gap-2 text-muted-foreground aria-pressed:text-foreground',
        DOT,
        DOT_COLOUR[safety],
        PRESSED_TINT[safety],
        className,
      )}
      {...props}
    >
      {label ?? SAFETY_LABEL[safety]}
      {children}
    </Toggle>
  )
}

export { SafetyBadge, SafetyToggle }
