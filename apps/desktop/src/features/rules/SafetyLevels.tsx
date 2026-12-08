import type { RuleView, Safety } from '@dclean/api'
import { SafetyBadge } from '@dclean/ui/patterns/safety'

const LEVELS: readonly Safety[] = ['safe', 'caution', 'dangerous']

/** What each safety level of a rule means, in the words of dclean-app. */
export function SafetyLevels({ rules }: { rules: RuleView[] }) {
  const notes = LEVELS.flatMap((safety) => {
    const rule = rules.find((r) => r.safety === safety)
    return rule === undefined ? [] : [{ safety, note: rule.safety_note }]
  })
  return (
    <dl className="m-0 grid grid-cols-3 gap-px overflow-hidden rounded-xl border bg-border max-md:grid-cols-1">
      {notes.map((level) => (
        <div key={level.safety} className="grid content-start gap-2 bg-card p-4">
          <dt>
            <SafetyBadge safety={level.safety} />
          </dt>
          <dd className="m-0 text-foreground/80">{level.note}</dd>
        </div>
      ))}
    </dl>
  )
}
