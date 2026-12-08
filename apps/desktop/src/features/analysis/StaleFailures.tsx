import type { Analysis } from '@dclean/api'

import { formatBytes, formatCount } from '@/lib/format'

import { ProjectLink, RuleLinks } from './AnalysisLinks'
import { failureGroups, staleTitle } from './findings'
import * as P from './Panels'

/** A bar of a ranked row: its length is the share of the largest value. */
function Meter({ value, max, label }: { value: number; max: number; label: string }) {
  return (
    <span className="grid grid-cols-[minmax(0,1fr)_9ch] items-center gap-2 text-sm">
      <span className="h-2 rounded-[2px] bg-muted">
        <span
          aria-hidden="true"
          className="block h-full rounded-[2px] bg-muted-foreground/60"
          style={{ width: `${max === 0 ? 0 : Math.max(2, (value * 100) / max)}%` }}
        />
      </span>
      <span className="text-right measured">{label}</span>
    </span>
  )
}

/** The stale projects, ranked by size, with their age; each links to its candidates in Cleanup. */
export function StalePanel({ stale }: { stale: Analysis['stale'] }) {
  const title = staleTitle(stale)
  const maxBytes = Math.max(0, ...stale.map((s) => s.cleanable_bytes))
  const maxDays = Math.max(0, ...stale.map((s) => s.days_unchanged))
  return (
    <P.Panel question="Which projects nobody works on?" title={title}>
      {stale.length === 0 ? (
        <p className="text-sm text-muted-foreground">
          Every project of the last scans changed in the last 30 days.
        </p>
      ) : (
        <ol className="m-0 grid list-none gap-3 p-0" aria-label={title}>
          <li
            aria-hidden="true"
            className="grid grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)_minmax(0,1fr)] gap-3 text-xs text-muted-foreground"
          >
            <span>Project</span>
            <span>Cleanable</span>
            <span>Days unchanged</span>
          </li>
          {stale.map((s) => (
            <li
              key={s.project}
              className="grid grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)_minmax(0,1fr)] items-center gap-3"
            >
              <ProjectLink project={s.project} />
              <Meter
                value={s.cleanable_bytes}
                max={maxBytes}
                label={formatBytes(s.cleanable_bytes)}
              />
              <Meter
                value={s.days_unchanged}
                max={maxDays}
                label={`${formatCount(s.days_unchanged)} d`}
              />
            </li>
          ))}
        </ol>
      )}
      <P.ShowData>
        <P.StaleTable stale={stale} />
      </P.ShowData>
    </P.Panel>
  )
}

/** The failed cleanups, grouped by the reason of the last error of each rule, with a next step. */
export function FailuresPanel({ failing }: { failing: Analysis['failing_rules'] }) {
  const groups = failureGroups(failing)
  const total = groups.reduce((sum, g) => sum + g.failures, 0)
  const title = `${formatCount(total)} failed ${total === 1 ? 'cleanup' : 'cleanups'}, most with "${groups[0]?.reason}"`
  return (
    <P.Panel question="What failed?" title={title}>
      <ul className="m-0 grid list-none gap-3 p-0">
        {groups.map((g) => (
          <li key={g.reason} className="grid gap-1">
            <span className="font-medium wrap-anywhere">
              {g.reason}: <span className="measured">{formatCount(g.failures)}</span>
            </span>
            <span className="text-sm text-foreground/80">{g.next}</span>
            <span className="flex flex-wrap gap-x-4 gap-y-1 text-sm">
              {g.rules.map((r) => (
                <RuleLinks key={r.rule_id} ruleId={r.rule_id} />
              ))}
            </span>
          </li>
        ))}
      </ul>
      <P.ShowData>
        <P.FailuresTable failing={failing} />
      </P.ShowData>
    </P.Panel>
  )
}
