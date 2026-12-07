import { SafetyBadge } from '@dclean/ui/patterns/safety'

const LEVELS = [
  { safety: 'safe', text: 'The tool creates it again by itself on the next build or install.' },
  { safety: 'caution', text: 'It comes back, but with a large download or some lost local state.' },
  {
    safety: 'dangerous',
    text: 'It can hold data that does not come back. Hidden from cleanup unless you show it.',
  },
] as const

/** What each safety level of a rule means. */
export function SafetyLevels() {
  return (
    <dl className="m-0 grid grid-cols-3 gap-px overflow-hidden rounded-xl border bg-border max-md:grid-cols-1">
      {LEVELS.map((level) => (
        <div key={level.safety} className="grid content-start gap-2 bg-card p-4">
          <dt>
            <SafetyBadge safety={level.safety} />
          </dt>
          <dd className="m-0 text-foreground/80">{level.text}</dd>
        </div>
      ))}
    </dl>
  )
}
