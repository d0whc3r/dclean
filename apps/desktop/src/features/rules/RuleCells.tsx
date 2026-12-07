import type { RuleView } from '@dclean/api'

import { formatBytes, formatCount } from '@/lib/format'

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
