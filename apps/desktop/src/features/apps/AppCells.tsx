import type { PartialReason } from '@dclean/api'
import { Tooltip, TooltipContent, TooltipTrigger } from '@dclean/ui/components/tooltip'

import { SOURCE_LABEL, type AppRow } from './filters'
import { partialSentence } from './plan'

/** The name of an app over its version (or its id) and its kind, as a button that opens the plan. */
export function AppName({ app, onOpen }: { app: AppRow; onOpen: (app: AppRow) => void }) {
  return (
    <button
      type="button"
      onClick={() => onOpen(app)}
      aria-label={`Show the uninstall plan of ${app.name}`}
      title={app.path}
      className="max-w-full min-w-0 cursor-pointer text-left after:absolute after:inset-0 after:content-['']"
    >
      <span className="block truncate text-foreground">{app.name}</span>
      <span className="block truncate text-xs text-muted-foreground">
        <span className="measured">{app.version ?? app.id}</span> · {SOURCE_LABEL[app.source]}
      </span>
    </button>
  )
}

/** A path on one line. A long path loses its start, so the name of the app stays in view. */
export function AppPath({ path }: { path: string }) {
  return (
    <span
      dir="rtl"
      title={path}
      className="block truncate text-left font-mono text-[0.9em] text-foreground/80"
    >
      <bdi>{path}</bdi>
    </span>
  )
}

/**
 * The muted "at least" mark before an incomplete size. Hover and keyboard focus open the reason,
 * which is also its accessible name.
 */
export function AtLeast({ partial }: { partial: PartialReason }) {
  const reason = `At least this size: the real size can be larger. ${partialSentence(partial)}`
  return (
    <Tooltip>
      <TooltipTrigger
        render={<button type="button" aria-label={reason} />}
        className="relative z-10 cursor-help rounded-sm px-0.5 text-muted-foreground focus-visible:outline-2 focus-visible:outline-ring"
      >
        ≥
      </TooltipTrigger>
      <TooltipContent>{reason}</TooltipContent>
    </Tooltip>
  )
}
