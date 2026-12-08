import type { RuleView } from '@dclean/api'
import { Badge } from '@dclean/ui/components/badge'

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

/** What a rule found on this machine now. */
export function Found({ rule }: { rule: RuleView }) {
  if (rule.found_count === 0) {
    return <span className="text-muted-foreground">none</span>
  }
  return (
    <>
      {formatCount(rule.found_count)}{' '}
      <span className="text-muted-foreground">{rule.found_count === 1 ? 'dir,' : 'dirs,'}</span>{' '}
      {formatBytes(rule.found_bytes)}
    </>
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
