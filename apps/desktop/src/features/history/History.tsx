import { useQuery } from '@tanstack/react-query'
import { useNavigate, useSearch } from '@tanstack/react-router'

import { LinkedFilter } from '@/components/LinkedFilter'
import { ViewHead } from '@/components/ViewHead'
import { SectionPending } from '@/features/shell/NoScan'
import { throwWhenEmpty } from '@/lib/section-queries'

import { Cleanups } from './Cleanups'
import { Excluded } from './Excluded'
import { linkedEntries } from './linked'
import { historyQuery } from './queries'

/** The recorded cleanups, and the paths that dclean leaves alone. */
export function History() {
  const entries = useQuery({ ...historyQuery, throwOnError: throwWhenEmpty }).data
  const search = useSearch({ from: '/history' })
  const navigate = useNavigate({ from: '/history' })
  if (entries === undefined) {
    return <SectionPending label="Reading the history" />
  }
  return (
    <section aria-labelledby="history-h" className="grid content-start gap-4">
      <ViewHead id="history-h" title="History" />
      {(search.q !== undefined || search.failed === true) && (
        <LinkedFilter onClear={() => void navigate({ search: {} })}>
          {search.failed === true ? 'The failed cleanups' : 'The cleanups'}
          {search.q === undefined ? '' : ` of ${search.q}`} only.
        </LinkedFilter>
      )}
      <div className="grid grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)] items-start gap-4 max-xl:grid-cols-1">
        <Cleanups entries={linkedEntries(entries, search)} />
        <Excluded />
      </div>
    </section>
  )
}
