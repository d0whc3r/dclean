import { useQuery } from '@tanstack/react-query'
import { useSearch } from '@tanstack/react-router'

import { NoScan, SectionPending } from '@/features/shell/NoScan'
import { stateQuery, throwWhenEmpty } from '@/lib/section-queries'

import { CleanupFilters } from './CleanupFilters'
import { ScanError } from './CleanupStates'
import { applyFilters, DEFAULT_FILTERS } from './filters'
import { candidatesQuery } from './queries'
import { setFilters, setSelected, useFilters, useSelected } from './view'
import { Workspace } from './Workspace'

/** The cleanup section: the filters over the list of candidates of the last scan. */
export function Cleanup() {
  const { path: linked } = useSearch({ from: '/cleanup' })
  const state = useQuery(stateQuery).data
  const candidates = useQuery({ ...candidatesQuery, throwOnError: throwWhenEmpty }).data
  const filters = useFilters()
  const selected = useSelected()

  if (state?.summary == null) {
    return <NoScan />
  }
  if (candidates === undefined) {
    return <SectionPending label="Reading the build artifacts of the last scan" />
  }
  return (
    <div className="grid gap-4">
      <CleanupFilters candidates={candidates} filters={filters} onChange={setFilters} />
      {state.error !== null && <ScanError message={state.error} root={state.root} />}
      <Workspace
        candidates={candidates}
        rows={applyFilters(candidates, filters)}
        linked={linked ?? null}
        selected={selected}
        onSelect={setSelected}
        onClearFilters={() => setFilters(DEFAULT_FILTERS)}
      />
    </div>
  )
}
