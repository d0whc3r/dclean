import { Checkbox } from '@dclean/ui/components/checkbox'
import { Link } from '@tanstack/react-router'
import { Ellipsis } from 'lucide-react'

import { Swatch } from '@/components/data'
import { GUARDED_TITLE } from '@/features/cleanup/grouping'
import { SAFETY_COLOR } from '@/lib/ecosystems'
import { formatCount } from '@/lib/format'

import type { EntryLink } from './entry-link'
import { ruleNames, worstSafety, type EntryInfo } from './findings'
import type { MenuAnchor } from './menu-anchor'

const LINK_SECTION: Record<EntryLink['to'], string> = {
  '/cleanup': 'Cleanup',
  '/caches': 'Tool caches',
  '/apps': 'Apps',
}

/** The number, the rules, and the least safe level of the findings of a row. */
export function FindingsMark({ info }: { info: EntryInfo }) {
  const { findings } = info
  const rules = ruleNames(findings).join(', ')
  const safety = worstSafety(findings)
  const label = safety.charAt(0).toUpperCase() + safety.slice(1)
  return (
    <span className="flex min-w-0 items-center gap-1.5 text-xs" title={`${label}: ${rules}`}>
      <Swatch color={SAFETY_COLOR[safety]} />
      <span className="sr-only">{label},</span>
      <span className="measured">{formatCount(findings.length)}</span>
      <span className="truncate text-muted-foreground">{rules}</span>
    </span>
  )
}

export function SectionLink({ link, name }: { link: EntryLink; name: string }) {
  return (
    <Link
      to={link.to}
      search={{ path: link.path }}
      // The row opens its folder on a click; the link goes to the section instead.
      onClick={(event) => event.stopPropagation()}
      onKeyDown={(event) => event.stopPropagation()}
      aria-label={`${link.to === '/apps' ? 'Uninstall' : 'Clean'} ${name} in ${LINK_SECTION[link.to]}`}
      className="text-xs text-foreground/80 underline hover:text-foreground"
    >
      In {LINK_SECTION[link.to]}
    </Link>
  )
}

/** The checkbox of a row with findings. It selects; its clicks and keys do not reach the grid. */
export function RowSelect({
  name,
  shown,
  checked,
  off,
  guarded,
  onToggle,
}: {
  name: string
  shown: boolean
  checked: boolean
  off: boolean
  /** Each finding of the row is guarded, so a bulk selection skips it. */
  guarded: boolean
  onToggle: () => void
}) {
  return (
    <span
      role="gridcell"
      tabIndex={-1}
      className="flex ps-4"
      onClick={(event) => event.stopPropagation()}
      onKeyDown={(event) => event.stopPropagation()}
    >
      {shown && (
        <Checkbox
          aria-label={`Select ${name}`}
          // The grid keeps one tab stop: Space selects the current row.
          tabIndex={-1}
          // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
          checked={checked}
          disabled={off}
          title={guarded ? GUARDED_TITLE : undefined}
          onCheckedChange={onToggle}
        />
      )}
    </span>
  )
}

/** The button that opens the actions of a row. */
export function RowMenuButton({
  name,
  onMenu,
}: {
  name: string
  onMenu: (anchor: MenuAnchor) => void
}) {
  return (
    <button
      type="button"
      aria-label={`Actions for ${name}`}
      aria-haspopup="menu"
      // The grid keeps one tab stop: Shift F10 or the menu key opens the actions.
      tabIndex={-1}
      onClick={(event) => {
        event.stopPropagation()
        onMenu(event.currentTarget)
      }}
      onKeyDown={(event) => event.stopPropagation()}
      className="grid size-7 place-items-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
    >
      <Ellipsis aria-hidden="true" className="size-4" />
    </button>
  )
}
