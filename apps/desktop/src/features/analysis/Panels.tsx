import type { Analysis, Delta, GroupDelta, Recommendation, ScanDiff } from '@dclean/api'
import { Card, CardContent, CardHeader, CardTitle } from '@dclean/ui/components/card'
import type { ReactNode } from 'react'

import { PathText } from '@/components/data'
import { formatBytes, formatCount } from '@/lib/format'

import { EcosystemLink, ProjectLink, RuleLinks } from './AnalysisLinks'
import { SimpleTable } from './SimpleTable'

export function Panel({ title, children }: { title: string; children: ReactNode }) {
  return (
    <Card>
      <CardHeader>
        <CardTitle>{title}</CardTitle>
      </CardHeader>
      <CardContent className="grid gap-3">{children}</CardContent>
    </Card>
  )
}

/** A table equivalent of a chart, folded. */
export function Days({ children }: { children: ReactNode }) {
  return (
    <details>
      <summary className="cursor-pointer text-sm text-muted-foreground">Show as a table</summary>
      {children}
    </details>
  )
}

function advice(r: Recommendation): string {
  switch (r.kind) {
    case 'regrowing': {
      return `regrew ${formatBytes(r.bytes)} after its last clean. Clean it on a schedule, or protect it if you need the artifacts.`
    }
    case 'failing': {
      return `failed ${formatCount(r.count)} times. Check the rule and the errors below.`
    }
    case 'stale': {
      return `holds ${formatBytes(r.bytes)} and did not change for ${formatCount(r.count)} days. Clean it.`
    }
  }
}

const KIND_LABEL = { regrowing: 'Regrowing', failing: 'Failing rule', stale: 'Stale' } as const

/** A few suggestions from the data. The kind is a word, not only a colour. */
export function Recommendations({ items }: { items: Recommendation[] }) {
  if (items.length === 0) {
    return <p className="text-muted-foreground">No recommendation for this range.</p>
  }
  return (
    <ul className="m-0 grid list-none gap-3 p-0">
      {items.map((r) => (
        <li key={`${r.kind} ${r.subject}`} className="grid gap-1">
          <span className="text-xs font-medium tracking-wide text-muted-foreground uppercase">
            {KIND_LABEL[r.kind]}
          </span>
          <span>
            {r.kind === 'failing' ? (
              <RuleLinks ruleId={r.subject} />
            ) : (
              <ProjectLink project={r.subject} />
            )}{' '}
            {advice(r)}
          </span>
        </li>
      ))}
    </ul>
  )
}

export function ByProject({ data }: { data: Analysis }) {
  return (
    <SimpleTable
      caption="Space freed by project"
      head={['Project', 'Freed', 'Cleanups', 'Failures']}
      empty="No project cleanup in this range."
      rows={data.by_project.map((g) => ({
        key: g.key,
        cells: [
          <ProjectLink key="p" project={g.key} />,
          formatBytes(g.freed_bytes),
          formatCount(g.cleanups),
          formatCount(g.failures),
        ],
      }))}
    />
  )
}

/** The ecosystem chart has this table as its equivalent. */
export function ByEcosystem({ data }: { data: Analysis }) {
  return (
    <SimpleTable
      caption="Space freed by ecosystem"
      head={['Ecosystem', 'Freed', 'Cleanups', 'Failures']}
      empty="No cleanup in this range."
      rows={data.by_ecosystem.map((g) => ({
        key: g.key,
        cells: [
          <EcosystemLink key="e" ecosystem={g.key} />,
          formatBytes(g.freed_bytes),
          formatCount(g.cleanups),
          formatCount(g.failures),
        ],
      }))}
    />
  )
}

export function RegrowthTable({ data }: { data: Analysis }) {
  return (
    <SimpleTable
      caption="Regrowth after a clean"
      head={['Project', 'Freed', 'Cleanable now', 'Scanned']}
      empty="No cleaned project holds artifacts again in a later scan."
      rows={data.regrowth.map((r) => ({
        key: r.project,
        cells: [
          <ProjectLink key="p" project={r.project} />,
          formatBytes(r.freed_bytes),
          formatBytes(r.cleanable_bytes),
          r.scanned_at.slice(0, 10),
        ],
      }))}
    />
  )
}

export function StaleTable({ data }: { data: Analysis }) {
  return (
    <SimpleTable
      caption="Stale projects"
      head={['Project', 'Cleanable', 'Days unchanged']}
      empty="No stale project in the last scans."
      rows={data.stale.map((s) => ({
        key: s.project,
        cells: [
          <ProjectLink key="p" project={s.project} />,
          formatBytes(s.cleanable_bytes),
          formatCount(s.days_unchanged),
        ],
      }))}
    />
  )
}

export function FailuresTable({ data }: { data: Analysis }) {
  return (
    <SimpleTable
      caption="Failures by rule"
      head={['Rule and last error', 'Failures', 'Cleanups']}
      empty="No failed cleanup in this range."
      rows={data.failing_rules.map((f) => ({
        key: f.rule_id,
        cells: [
          <span key="r" className="grid gap-1">
            <RuleLinks ruleId={f.rule_id} />
            <span className="text-xs text-muted-foreground">
              {f.last_error ?? 'No message'}: <PathText path={f.last_path} />
            </span>
          </span>,
          formatCount(f.failures),
          formatCount(f.cleanups),
        ],
      }))}
    />
  )
}

/** The table equivalent of the chart of the days. */
export function DaysTable({ data }: { data: Analysis }) {
  return (
    <SimpleTable
      caption="Space freed by day"
      head={['Day (UTC)', 'Freed', 'In the Trash', 'Cleanups', 'Failures']}
      empty="No cleanup in this range."
      rows={data.by_day.map((d) => ({
        key: d.day,
        cells: [
          d.day,
          formatBytes(d.freed_bytes),
          formatBytes(d.trashed_bytes),
          formatCount(d.cleanups),
          formatCount(d.failures),
        ],
      }))}
    />
  )
}

function signOf(n: number): string {
  if (n > 0) {
    return '+'
  }
  return n < 0 ? '−' : ''
}

/** A change in bytes with its sign, and its percent when the previous value is not 0. */
function change(d: Delta): string {
  const sign = signOf(d.change)
  const bytes = `${sign}${formatBytes(Math.abs(d.change))}`
  return d.percent === null ? bytes : `${bytes} (${sign}${Math.abs(d.percent).toFixed(0)}%)`
}

/** "gone" says only that the scan did not find it: it can be cleaned, moved, or renamed. */
const STATUS = {
  new: 'new',
  gone: 'not found now',
  grown: 'grew',
  reduced: 'shrank',
  unchanged: 'same',
} as const

function GroupTable({
  caption,
  head,
  groups,
  kind,
}: {
  caption: string
  head: string
  groups: GroupDelta[]
  kind: 'ecosystem' | 'project'
}) {
  return (
    <SimpleTable
      caption={caption}
      head={[head, 'Now', 'Before', 'Change']}
      empty={`No ${head.toLowerCase()} changed.`}
      rows={groups
        .filter((g) => g.status !== 'unchanged')
        .map((g) => ({
          key: g.key,
          cells: [
            kind === 'ecosystem' ? (
              <EcosystemLink key="e" ecosystem={g.key} />
            ) : (
              <ProjectLink key="p" project={g.key} />
            ),
            formatBytes(g.delta.current),
            formatBytes(g.delta.previous),
            `${change(g.delta)}, ${STATUS[g.status]}`,
          ],
        }))}
    />
  )
}

/** The newest scan of the current folder against the scan before it. */
export function ScanDiffView({ diff }: { diff: ScanDiff | undefined }) {
  if (diff === undefined) {
    return <p className="text-muted-foreground">Reading the scans.</p>
  }
  if (diff.reason !== null || diff.cleanable === null || diff.total === null) {
    return <p className="text-muted-foreground">{diff.reason}</p>
  }
  return (
    <div className="grid gap-3">
      <p>
        Cleanable now {formatBytes(diff.cleanable.current)}, {change(diff.cleanable)} since the scan
        of {diff.previous_at?.slice(0, 10)}. Scanned size {formatBytes(diff.total.current)},{' '}
        {change(diff.total)}.
      </p>
      {diff.caution !== null && (
        <p role="note" className="text-sm text-muted-foreground">
          {diff.caution}
        </p>
      )}
      <GroupTable
        caption="Cleanable bytes by ecosystem since the previous scan"
        head="Ecosystem"
        groups={diff.by_ecosystem}
        kind="ecosystem"
      />
      <GroupTable
        caption="Cleanable bytes by project since the previous scan"
        head="Project"
        groups={diff.by_project}
        kind="project"
      />
    </div>
  )
}
