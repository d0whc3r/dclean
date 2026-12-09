import { cn } from '@dclean/ui/lib/utils'

/** One key, such as `Enter` or `Shift F10`, drawn as a key cap. */
export function Kbd({ children }: { children: string }) {
  return (
    <kbd className="inline-flex h-5 min-w-5 items-center justify-center rounded border border-input bg-muted px-1.5 font-mono text-[0.7rem] leading-none text-foreground/80">
      {children}
    </kbd>
  )
}

/** The keys that do one action, each drawn as a key cap. */
export interface KeyHint {
  keys: readonly string[]
  action: string
}

/**
 * The keys of a view as a list of hints. Each hint keeps its keys and its action on one line, and
 * the hints wrap as whole units, so a narrow panel never overlaps them.
 */
export function KeyHints({
  hints,
  label = 'Keyboard shortcuts',
  className,
}: {
  hints: readonly KeyHint[]
  label?: string
  className?: string
}) {
  return (
    <ul
      aria-label={label}
      className={cn(
        'm-0 flex list-none flex-wrap items-center gap-x-4 gap-y-2 p-0 text-xs text-muted-foreground',
        className,
      )}
    >
      {hints.map((hint) => (
        <li key={hint.action} className="inline-flex items-center gap-1.5 whitespace-nowrap">
          <span className="inline-flex items-center gap-0.5">
            {hint.keys.map((key) => (
              <Kbd key={key}>{key}</Kbd>
            ))}
          </span>
          {hint.action}
        </li>
      ))}
    </ul>
  )
}
