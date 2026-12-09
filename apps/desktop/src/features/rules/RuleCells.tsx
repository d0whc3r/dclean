import type { RuleView } from '@dclean/api'
import { Badge } from '@dclean/ui/components/badge'
import { Button } from '@dclean/ui/components/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@dclean/ui/components/tooltip'
import { Info } from 'lucide-react'

import { formatBytes, formatCount } from '@/lib/format'

import { ORIGIN_LABEL } from './filters'

/** What a rule matches: its cache paths, or its folders next to its markers. */
export function Matches({ rule }: { rule: RuleView }) {
  if (rule.kind === 'cache') {
    return (
      <span className="font-mono text-[0.9em] wrap-anywhere text-foreground/80">
        {rule.paths.join(', ')}
      </span>
    )
  }
  return (
    <span className="font-mono text-[0.9em] wrap-anywhere text-foreground/80">
      {rule.dirs.join(', ')} <span className="font-sans text-muted-foreground">next to</span>{' '}
      {rule.markers.join(', ')}
    </span>
  )
}

const STATE_LABEL = { off: 'off', not_evaluated: 'not evaluated' } as const

/** What a rule found on this machine now: its state, or a badge with the match count and the size. */
export function Found({ rule }: { rule: RuleView }) {
  if (rule.state === 'off' || rule.state === 'not_evaluated') {
    const label = STATE_LABEL[rule.state]
    return (
      <Tooltip>
        <TooltipTrigger
          render={
            <button
              type="button"
              aria-label={`${label}: ${rule.state_reason}`}
              className="cursor-default rounded-sm text-muted-foreground focus-visible:outline-2"
            />
          }
        >
          {label}
        </TooltipTrigger>
        <TooltipContent>
          {label[0].toUpperCase() + label.slice(1)}: {rule.state_reason}.
        </TooltipContent>
      </Tooltip>
    )
  }
  if (rule.state === 'no_match') {
    return <span className="text-muted-foreground">none</span>
  }
  return (
    <span className="inline-flex items-center gap-2">
      <Badge variant="secondary" className="measured">
        {formatCount(rule.found_count)}
        <span className="sr-only">{rule.found_count === 1 ? ' match' : ' matches'}</span>
      </Badge>
      {formatBytes(rule.found_bytes)}
      {rule.state === 'report_only' && <Badge variant="outline">report only</Badge>}
    </span>
  )
}

/** An info button with the one-line summary of a rule on hover and focus; it opens the details. */
export function RuleHint({ rule, onOpen }: { rule: RuleView; onOpen: (id: string) => void }) {
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <Button variant="ghost" size="icon-sm" aria-label={`Details of the rule ${rule.name}`} />
        }
        onClick={() => onOpen(rule.id)}
      >
        <Info aria-hidden="true" />
      </TooltipTrigger>
      <TooltipContent>{rule.summary}</TooltipContent>
    </Tooltip>
  )
}

const ORIGIN_VARIANT = {
  builtin: 'secondary',
  override: 'outline',
  custom: 'outline',
  proposed: 'default',
  package: 'secondary',
  external: 'secondary',
} as const

/** Where a rule comes from, with its file in rules.d as the title. */
export function OriginBadge({ rule }: { rule: RuleView }) {
  return (
    <Badge
      variant={ORIGIN_VARIANT[rule.origin]}
      title={rule.file === null ? 'Built into dclean' : `rules.d/${rule.file}`}
    >
      {ORIGIN_LABEL[rule.origin]}
    </Badge>
  )
}
