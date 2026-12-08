import { useQuery } from '@tanstack/react-query'
import { useDeferredValue, useState } from 'react'

import { ViewHead } from '@/components/ViewHead'
import { SectionPending } from '@/features/shell/NoScan'
import { formatBytes, formatCount } from '@/lib/format'

import { AnalysisCharts } from './AnalysisCharts'
import { AnalysisFilters } from './AnalysisFilters'
import { AnalysisSummary } from './AnalysisSummary'
import { EMPTY_FORM, toFilter } from './filters'
import { analysisQuery, scanDiffQuery, useRuleSpace } from './queries'

/** The findings of the history of cleanups and scans: a summary, then one chart per question. */
export function Analysis() {
  const [form, setForm] = useState(EMPTY_FORM)
  const deferred = useDeferredValue(form)
  const data = useQuery(analysisQuery(toFilter(deferred))).data
  const diff = useQuery(scanDiffQuery()).data
  const rules = useRuleSpace(deferred)
  if (data === undefined) {
    return <SectionPending label="Reading the history" />
  }
  return (
    <section aria-labelledby="analysis-h" className="grid content-start gap-4">
      <ViewHead id="analysis-h" title="Analysis">
        {formatBytes(data.freed_bytes)} freed by {counted(data.cleanups, 'cleanup')}, with{' '}
        {counted(data.failures, 'failure')}. The filters apply to every chart. The dates, the
        action, and the result apply to the history only.
      </ViewHead>
      <AnalysisFilters
        form={form}
        ecosystems={data.ecosystems}
        ruleIds={data.rule_ids}
        onChange={setForm}
      />
      <AnalysisSummary data={data} diff={diff} rules={rules} form={deferred} />
      <AnalysisCharts data={data} diff={diff} rules={rules} form={deferred} />
    </section>
  )
}

/** `n` with the noun, plural unless `n` is 1. */
function counted(n: number, noun: string): string {
  return `${formatCount(n)} ${noun}${n === 1 ? '' : 's'}`
}
