import type { Analysis, Delta, GroupDelta, ScanDiff } from '@dclean/api'
import { Card, CardContent, CardHeader, CardTitle } from '@dclean/ui/components/card'
import type { ReactNode } from 'react'

import { PathText } from '@/components/data'
import { formatBytes, formatCount } from '@/lib/format'

import { EcosystemLink, ProjectLink, RuleLink, RuleLinks } from './AnalysisLinks'
import { deletedBytes, signed, signOf } from './chart-data'
import { SimpleTable } from './SimpleTable'

/** A panel that answers one question, with the finding as its title. */
export function Panel({
  question,
  title,
  children,
}: {
  question?: string
  title: string
  children: ReactNode
}) {
  return (
    <Card className="min-w-0">
      <CardHeader>
        {question !== undefined && (
          <p className="text-xs font-medium tracking-wide text-muted-foreground uppercase">
            {question}
          </p>
        )}
        <CardTitle>
          <h2>{title}</h2>
        </CardTitle>
      </CardHeader>
      <CardContent className="grid gap-3">{children}</CardContent>
    </Card>
  )
}

/** The table equivalent of a chart, with the exact numbers, folded. */
export function ShowData({ children }: { children: ReactNode }) {
  return (
    <details className="min-w-0">
      <summary className="w-fit cursor-pointer rounded-sm text-sm text-muted-foreground focus-visible:outline-2">
        Show data
      </summary>
      {children}
    </details>
  )
}

export function ByProject({ data }: { data: Analysis }) {
  return (
    <SimpleTable
      caption="Space freed by project folder"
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
      head={['Project', 'Rule', 'Came back', 'Cleaned', 'Scanned']}
      empty="No cleaned project holds artifacts again in a later scan."
      rows={data.regrowth.map((r) => ({
        key: r.project,
        cells: [
          <ProjectLink key="p" project={r.project} />,
          <RuleLink key="r" ruleId={r.rule_id} />,
          formatBytes(r.cleanable_bytes),
          r.cleaned_at.slice(0, 10),
          r.scanned_at.slice(0, 10),
        ],
      }))}
    />
  )
}

export function StaleTable({ stale }: { stale: Analysis['stale'] }) {
  return (
    <SimpleTable
      caption="Stale projects"
      head={['Project', 'Cleanable', 'Days unchanged']}
      empty="No stale project in the last scans."
      rows={stale.map((s) => ({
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

export function FailuresTable({ failing }: { failing: Analysis['failing_rules'] }) {
  return (
    <SimpleTable
      caption="Failures by rule"
      head={['Rule and last error', 'Failures', 'Cleanups']}
      empty="No failed cleanup in this range."
      rows={failing.map((f) => ({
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
      head={['Day (UTC)', 'Deleted', 'Command', 'Trash', 'Cleanups', 'Failures']}
      empty="No cleanup in this range."
      rows={data.by_day.map((d) => ({
        key: d.day,
        cells: [
          <span key="d" className="whitespace-nowrap">
            {d.day}
          </span>,
          formatBytes(deletedBytes(d)),
          formatBytes(d.command_bytes),
          formatBytes(d.trashed_bytes),
          formatCount(d.cleanups),
          formatCount(d.failures),
        ],
      }))}
    />
  )
}

/** A change in bytes with its sign, and its percent when the previous value is not 0. */
function change(d: Delta): string {
  const sign = signOf(d.change)
  const bytes = signed(d.change)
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
