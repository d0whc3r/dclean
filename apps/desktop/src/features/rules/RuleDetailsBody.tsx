import type { RuleDetails } from '@dclean/api'
import { Badge } from '@dclean/ui/components/badge'
import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'

import { PathText } from '@/components/data'
import { CommandDocs } from '@/features/cleanup/InspectorFacts'
import { formatBytes, formatCount } from '@/lib/format'

const LINK =
  'justify-self-start rounded-sm underline-offset-4 hover:underline focus-visible:outline-2'

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="grid gap-1.5" aria-label={title}>
      <h3 className="m-0 text-xs font-medium text-muted-foreground">{title}</h3>
      {children}
    </section>
  )
}

/** The markers and folders of a project rule, or each cache path on this machine. */
function Matches({ details }: { details: RuleDetails }) {
  const { rule, paths } = details
  if (rule.kind === 'project') {
    return (
      <p className="m-0">
        Folders named <code>{rule.dirs.join(', ')}</code> next to{' '}
        <code>{rule.markers.join(', ')}</code>.
      </p>
    )
  }
  return (
    <ul className="m-0 grid list-none gap-1 p-0">
      {paths.map((path) => (
        <li key={path.path} className="flex flex-wrap items-center gap-2">
          <PathText path={path.expanded ?? path.path} />
          <Badge variant={path.exists ? 'secondary' : 'outline'}>
            {path.exists ? 'exists' : 'missing'}
          </Badge>
        </li>
      ))}
    </ul>
  )
}

/** The state of the rule with its reason, and what the last scan found for it. */
function LastScan({ details }: { details: RuleDetails }) {
  const { rule, largest } = details
  if (rule.state === 'off') {
    return <p className="m-0 text-muted-foreground">Off: {rule.state_reason}.</p>
  }
  if (rule.state === 'not_evaluated') {
    return <p className="m-0 text-muted-foreground">Not evaluated: {rule.state_reason}.</p>
  }
  if (rule.state === 'no_match') {
    return <p className="m-0 text-muted-foreground">No match: {rule.state_reason}.</p>
  }
  return (
    <>
      <p className="m-0">
        <span className="measured">{formatCount(rule.found_count)}</span>{' '}
        {rule.found_count === 1 ? 'match' : 'matches'},{' '}
        <span className="measured">{formatBytes(rule.found_bytes)}</span>
        {rule.state === 'report_only' && ', report only: not in the cleanable total'}. The largest:
      </p>
      <ul className="m-0 grid list-none gap-1 p-0">
        {largest.map((match) => (
          <li key={match.path} className="flex items-baseline justify-between gap-3">
            <PathText path={match.path} />
            <span className="measured">{formatBytes(match.bytes)}</span>
          </li>
        ))}
      </ul>
      {rule.kind === 'project' ? (
        <Link to="/cleanup" search={{ rule: rule.id, safety: rule.safety }} className={LINK}>
          Show its matches in Cleanup
        </Link>
      ) : (
        <Link to="/caches" search={{ rule: rule.id }} className={LINK}>
          Show its caches in Tool caches
        </Link>
      )}
    </>
  )
}

/** What dclean checked for a rule: its source, its platform, the path, and what a cleanup may do. */
function Disposition({
  disposition,
  reportOnly,
}: {
  disposition: NonNullable<RuleDetails['rule']['disposition']>
  reportOnly: boolean
}) {
  const rows = [
    ['Source', disposition.source],
    ['Platform', disposition.platform],
    ['Checked', disposition.checked],
    ['Cleanup', disposition.clean],
    ['Off because', disposition.off_reason],
  ] as const
  return (
    <>
      {reportOnly && (
        <Badge variant="outline" className="justify-self-start">
          report only
        </Badge>
      )}
      <dl className="m-0 grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
        {rows.map(([label, text]) =>
          text ? (
            <div key={label} className="contents">
              <dt className="text-muted-foreground">{label}</dt>
              <dd className="m-0 wrap-anywhere">{text}</dd>
            </div>
          ) : null,
        )}
      </dl>
    </>
  )
}

/** The sections of the details of a rule. */
export function RuleDetailsBody({ details }: { details: RuleDetails }) {
  const { rule } = details
  return (
    <div className="grid gap-4 text-sm">
      <Section title="What it matches">
        <Matches details={details} />
        <p className="m-0 text-foreground/80">{rule.safety_note}</p>
      </Section>
      <Section title="What cleaning does">
        <p className="m-0">{details.cleaning}</p>
        {rule.restore !== '' && <p className="m-0 text-foreground/80">Restore: {rule.restore}</p>}
      </Section>
      <Section title="Limits">
        <p className="m-0">{details.limits}</p>
      </Section>
      <Section title="Sources">
        <p className="m-0">{details.source}</p>
        {rule.docs_url !== null && (
          <>
            <span className="font-mono text-xs wrap-anywhere text-muted-foreground">
              {rule.docs_url}
            </span>
            <CommandDocs ruleId={rule.id} />
          </>
        )}
      </Section>
      {rule.disposition && (
        <Section title="Check against the documentation">
          <Disposition disposition={rule.disposition} reportOnly={rule.report_only} />
        </Section>
      )}
      <Section title="Last scan">
        <LastScan details={details} />
      </Section>
    </div>
  )
}
