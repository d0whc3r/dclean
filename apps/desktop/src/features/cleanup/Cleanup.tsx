import { useQuery } from '@tanstack/react-query'
import { useNavigate, useSearch } from '@tanstack/react-router'

import { NoScan, SectionPending } from '@/features/shell/NoScan'
import { stateQuery, throwWhenEmpty } from '@/lib/section-queries'

import { RuleLinkNotice, ScanError } from './CleanupStates'
import { CleanupTabs } from './CleanupTabs'
import { useLinkedFilter } from './linked'
import { candidatesQuery } from './queries'
import { clearFilters } from './view'
import { Workspace } from './Workspace'

/**
 * The cleanup section: the filters over the list of candidates of the last scan, or the read-only
 * previews while a scan runs. The linked worktrees of a local scan are in a second tab, so each
 * list has the height of the window.
 */
export function Cleanup() {
  const search = useSearch({ from: '/cleanup' })
  const navigate = useNavigate({ from: '/cleanup' })
  const linked = search.path
  useLinkedFilter(search)
  const state = useQuery(stateQuery).data
  const candidates = useQuery({ ...candidatesQuery, throwOnError: throwWhenEmpty }).data
  const local = state?.imported === null

  // While a scan runs, the summary is the one of the cached tree, which has no candidate.
  if (state?.summary == null || state.scanning) {
    return <NoScan candidates={candidates} />
  }
  if (candidates === undefined) {
    return <SectionPending label="Reading the build artifacts of the last scan" />
  }
  const workspace = (
    <div className="grid gap-4">
      <Workspace
        candidates={candidates}
        linked={linked ?? null}
        notice={
          <>
            {state.error != null && <ScanError message={state.error} root={state.root} />}
            <RuleLinkNotice rule={search.rule} />
          </>
        }
        onClearFilters={clearFilters}
        onExplore={(path) => void navigate({ to: '/explorer', search: { path } })}
      />
    </div>
  )
  return <CleanupTabs local={local} artifacts={workspace} count={candidates.length} />
}
