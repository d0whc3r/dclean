import { SafetyBadge } from '@dclean/ui/patterns/safety'

import { formatBytes, formatCount } from '@/lib/format'

import { SpaceRuleLink } from './AnalysisLinks'
import type { RuleSpace } from './chart-data'
import { SimpleTable } from './SimpleTable'

/** The table equivalent of the chart of the space: each rule, linked to its items in Cleanup or Tool caches. */
export function SpaceTable({ rules }: { rules: readonly RuleSpace[] }) {
  return (
    <SimpleTable
      caption="Cleanable space by rule"
      head={['Rule', 'Safety', 'Cleanable', 'Items']}
      empty="No cleanable item in the last scan."
      rows={rules.map((r) => ({
        key: r.key,
        cells: [
          <SpaceRuleLink key="r" rule={r} />,
          <SafetyBadge key="s" safety={r.safety} />,
          formatBytes(r.bytes),
          formatCount(r.items),
        ],
      }))}
    />
  )
}
