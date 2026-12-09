import type { Analysis, ScanDiff } from '@dclean/api'
import type { ReactNode } from 'react'

import { formatCount } from '@/lib/format'

import * as D from './chart-data'
import { BarsChart, FreedChart, Legend } from './charts'
import type { AnalysisForm } from './filters'
import * as F from './findings'
import * as P from './Panels'
import { SpaceTable } from './SpaceTable'
import { FailuresPanel, StalePanel } from './StaleFailures'

/** A chart and its text equivalent; a chart with no data shows its caption only. */
function Figure({ chart, caption }: { chart: ReactNode; caption: string }) {
  return (
    <figure className="m-0 grid min-w-0 gap-2">
      {chart}
      <figcaption className="text-sm text-muted-foreground">{caption}</figcaption>
    </figure>
  )
}

/** Where the cleanable space of the last scan is, by rule, colored by safety. */
function SpacePanel({ rules }: { rules: D.RuleSpace[] | undefined }) {
  if (rules === undefined) {
    return (
      <P.Panel question="Where is the space?" title="Reading the last scan">
        <p className="text-muted-foreground">Reading the candidates of the last scan.</p>
      </P.Panel>
    )
  }
  const title = F.spaceTitle(rules)
  const bars = D.spaceBars(rules)
  return (
    <P.Panel question="Where is the space?" title={title}>
      {bars.length > 0 && <Legend items={D.SAFETY_LEGEND} />}
      <Figure
        chart={<BarsChart bars={bars} label={title} />}
        caption={
          bars.length > 0
            ? `The ${formatCount(bars.length)} largest rules of the last scan, tool caches included, by disk usage. The color is the safety of the rule.`
            : 'Run a scan to see where the space is.'
        }
      />
      <P.ShowData>
        <SpaceTable rules={rules} />
      </P.ShowData>
    </P.Panel>
  )
}

/** What changed since the previous scan, as diverging bars. */
function ChangePanel({ diff, form }: { diff: ScanDiff | undefined; form: AnalysisForm }) {
  const question = 'What changed since the previous scan?'
  if (diff?.cleanable == null) {
    return (
      <P.Panel question={question} title="No comparison yet">
        <p className="text-muted-foreground">{F.grew(diff, form).note}</p>
      </P.Panel>
    )
  }
  const { groups, ecosystems } = F.diffInScope(diff, form)
  const bars = D.changeBars(groups, ecosystems)
  const title = F.changeTitle(bars, diff)
  const scope = ecosystems ? 'ecosystem' : 'project'
  return (
    <P.Panel question={question} title={title}>
      <Figure
        chart={<BarsChart bars={bars} label={title} />}
        caption={
          bars.length > 0
            ? `Cleanable bytes by ${scope}: growth to the right, shrink to the left.`
            : 'No cleanable bytes changed in this scope. Scan again later to compare.'
        }
      />
      <P.ShowData>
        <P.ScanDiffView diff={diff} />
      </P.ShowData>
    </P.Panel>
  )
}

function FreedPanel({ data }: { data: Analysis }) {
  const title = F.freedTitle(data)
  return (
    <P.Panel question="How much space did cleaning free?" title={title}>
      <Figure
        chart={<FreedChart days={data.by_day} label={title} />}
        caption={
          data.by_day.length > 0
            ? 'Space freed by day and method. A move to the Trash frees space only when the Trash is emptied.'
            : 'No cleanup in this period. Clean items in Cleanup, or widen the dates.'
        }
      />
      <P.ShowData>
        <P.DaysTable data={data} />
        <P.ByEcosystem data={data} />
        <P.ByProject data={data} />
      </P.ShowData>
    </P.Panel>
  )
}

function RegrowthPanel({ data }: { data: Analysis }) {
  const rules = D.ruleRegrowth(data.regrowth)
  const title = F.regrowthTitle(rules)
  return (
    <P.Panel question="What comes back after a clean?" title={title}>
      <Figure
        chart={<BarsChart bars={D.regrowthBars(rules)} label={title} />}
        caption={
          rules.length > 0
            ? 'Bytes that came back each day after the last clean, by the rule of that clean. A fast rule is worth a schedule.'
            : 'Scan again some days after a clean to see what comes back.'
        }
      />
      <P.ShowData>
        <P.RegrowthTable data={data} />
      </P.ShowData>
    </P.Panel>
  )
}

/** One panel for each question of the Analysis section. Failures show only when there are some. */
export function AnalysisCharts({
  data,
  diff,
  rules,
  form,
}: {
  data: Analysis
  diff: ScanDiff | undefined
  rules: D.RuleSpace[] | undefined
  form: AnalysisForm
}) {
  return (
    <div className="grid grid-cols-[repeat(2,minmax(0,1fr))] items-start gap-4 compact:grid-cols-1">
      <SpacePanel rules={rules} />
      <ChangePanel diff={diff} form={form} />
      <FreedPanel data={data} />
      <RegrowthPanel data={data} />
      <StalePanel stale={data.stale} />
      {data.failing_rules.length > 0 && <FailuresPanel failing={data.failing_rules} />}
    </div>
  )
}
