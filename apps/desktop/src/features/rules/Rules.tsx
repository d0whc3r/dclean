import type { RuleView } from '@dclean/api'
import { SafetyBadge } from '@dclean/ui/patterns/safety'
import { Segmented } from '@dclean/ui/patterns/segmented'
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { ViewHead } from '@/components/ViewHead'
import { SectionPending } from '@/features/shell/NoScan'
import { rulesQuery, throwWhenEmpty } from '@/lib/queries'

import { RuleGroup, RuleTable } from './RuleTable'

type Kind = 'all' | RuleView['kind']

const KINDS = [
  { value: 'all', label: 'All' },
  { value: 'project', label: 'Project' },
  { value: 'cache', label: 'Tool cache' },
] as const

const LEVELS = [
  { safety: 'safe', text: 'The tool creates it again by itself on the next build or install.' },
  { safety: 'caution', text: 'It comes back, but with a large download or some lost local state.' },
  {
    safety: 'dangerous',
    text: 'It can hold data that does not come back. Hidden from cleanup unless you show it.',
  },
] as const

/** The rules that say when a folder is a cache or a build artifact. Each rule has a switch. */
export function Rules() {
  const rules = useQuery({ ...rulesQuery, throwOnError: throwWhenEmpty }).data
  const [kind, setKind] = useState<Kind>('all')
  if (rules === undefined) {
    return <SectionPending label="Reading the rules" />
  }
  const shown = rules.filter((rule) => kind === 'all' || rule.kind === kind)
  const found = shown.filter((rule) => rule.found_count > 0)
  const other = shown.filter((rule) => rule.found_count === 0)

  return (
    <section aria-labelledby="rules-h" className="grid content-start gap-4">
      <ViewHead id="rules-h" title="Rules">
        A rule says when a folder is a cache or a build artifact. A project rule needs a marker file
        beside the folder, so <span className="measured">target</span> counts only next to{' '}
        <span className="measured">Cargo.toml</span>.
      </ViewHead>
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
      <div>
        <Segmented label="Rule kind" value={kind} options={KINDS} onValueChange={setKind} />
      </div>
      <RuleGroup id="rules-found" title="Found on this machine" count={found.length}>
        {found.length > 0 ? (
          <RuleTable rules={found} />
        ) : (
          <p className="text-muted-foreground">
            No rule found anything yet. Scan a folder, or open Tool caches to measure the caches.
          </p>
        )}
      </RuleGroup>
      <RuleGroup id="rules-other" title="Other rules in dclean" count={other.length}>
        <RuleTable rules={other} />
      </RuleGroup>
      <p className="text-xs text-muted-foreground">
        Project rules come from kondo (MIT). Tool cache paths are not yet checked against each
        tool’s documentation.
      </p>
    </section>
  )
}
