import { Card } from '@dclean/ui/components/card'
import { useNavigate, useSearch } from '@tanstack/react-router'

import { LinkedFilter } from '@/components/LinkedFilter'
import { ViewHead } from '@/components/ViewHead'
import { useStartJobs } from '@/lib/job-queries'
import { cachesLinkNote, keepsCache } from '@/lib/links'
import { useKeepKey } from '@/lib/scan-events'

import { CachesPending, NoCaches } from './CacheStates'
import { CacheTable } from './CacheTable'
import { useCaches, useRefreshCaches } from './queries'

/** The global caches of package managers and build tools, outside the projects. */
export function Caches() {
  const caches = useCaches()
  const refresh = useRefreshCaches()
  const start = useStartJobs()
  const read = useKeepKey(caches)
  const search = useSearch({ from: '/caches' })
  const navigate = useNavigate({ from: '/caches' })
  const shown = caches.data?.filter((cache) => keepsCache(cache, search))
  const note = cachesLinkNote(search)

  return (
    <section aria-labelledby="caches-h" className="grid content-start gap-4">
      <ViewHead id="caches-h" title="Tool caches">
        Global caches of package managers and build tools, outside your projects. When a tool has
        its own clean command, dclean runs it, because the tool knows what is still in use.
      </ViewHead>
      {note !== null && (
        <LinkedFilter onClear={() => void navigate({ search: {} })}>{note}</LinkedFilter>
      )}
      <Card className={caches.data?.length === 0 ? 'p-0' : 'p-4'}>
        {caches.isPending && <CachesPending />}
        {caches.data?.length === 0 && <NoCaches />}
        {shown !== undefined && caches.data !== undefined && caches.data.length > 0 && (
          <CacheTable
            caches={shown}
            current={search.path ?? null}
            busy={start.isPending}
            onTrash={(path) => start.mutate([{ path, action: 'trash' }])}
            onRun={(path) => start.mutate([{ path, action: 'command' }])}
            onExplore={(path) => void navigate({ to: '/explorer', search: { path } })}
            // Refresh shows the caches as they are now, without the cleaned ones.
            keepKey={read === null || refresh.isPending ? null : `${read} ${note ?? ''}`}
            refreshing={refresh.isPending}
            onRefresh={() => refresh.mutate()}
          />
        )}
      </Card>
    </section>
  )
}
