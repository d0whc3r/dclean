import { useQuery } from '@tanstack/react-query'
import { useDeferredValue, useState } from 'react'

import { ViewHead } from '@/components/ViewHead'
import { SectionPending } from '@/features/shell/NoScan'
import { formatBytes, formatCount } from '@/lib/format'

import { AnalysisFilters } from './AnalysisFilters'
import { EcosystemChart, FreedChart } from './charts'
import { EMPTY_FORM, toFilter } from './filters'
import * as P from './Panels'
import { analysisQuery, scanDiffQuery } from './queries'

/** The history of cleanups and scans: space freed, regrowth, stale projects, and failures. */
export function Analysis() {
  const [form, setForm] = useState(EMPTY_FORM)
  const filter = toFilter(useDeferredValue(form))
  const data = useQuery(analysisQuery(filter)).data
  const diff = useQuery(scanDiffQuery()).data
  if (data === undefined) {
    return <SectionPending label="Reading the history" />
  }
  return (
    <section aria-labelledby="analysis-h" className="grid content-start gap-4">
      <ViewHead id="analysis-h" title="Analysis">
        {formatBytes(data.freed_bytes)} freed by {formatCount(data.cleanups)} cleanups, with{' '}
        {formatCount(data.failures)} failures. A move to the Trash frees space only when the Trash
        is emptied.
      </ViewHead>
      <AnalysisFilters
        form={form}
        ecosystems={data.ecosystems}
        ruleIds={data.rule_ids}
        onChange={setForm}
      />
      <div className="grid grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)] items-start gap-4 max-xl:grid-cols-1">
        <P.Panel title="Space freed over time">
          <FreedChart days={data.by_day} />
          <P.Days>
            <P.DaysTable data={data} />
          </P.Days>
        </P.Panel>
        <P.Panel title="Recommendations">
          <P.Recommendations items={data.recommendations} />
        </P.Panel>
        <P.Panel title="Since the previous scan">
          <P.ScanDiffView diff={diff} />
        </P.Panel>
        <P.Panel title="By ecosystem">
          <EcosystemChart groups={data.by_ecosystem} />
          <P.Days>
            <P.ByEcosystem data={data} />
          </P.Days>
        </P.Panel>
        <P.Panel title="By project">
          <P.ByProject data={data} />
        </P.Panel>
        <P.Panel title="Regrowth after a clean">
          <P.RegrowthTable data={data} />
        </P.Panel>
        <P.Panel title="Stale projects (30 days or more)">
          <P.StaleTable data={data} />
        </P.Panel>
        <P.Panel title="Failures">
          <P.FailuresTable data={data} />
        </P.Panel>
      </div>
    </section>
  )
}
