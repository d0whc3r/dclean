import { Card } from '@dclean/ui/components/card'
import { useQuery } from '@tanstack/react-query'
import { useNavigate, useSearch } from '@tanstack/react-router'

import { LinkedFilter } from '@/components/LinkedFilter'
import { ViewHead } from '@/components/ViewHead'
import { ecoName } from '@/lib/ecosystems'
import { useStartJobs } from '@/lib/job-queries'
import { throwWhenEmpty } from '@/lib/section-queries'

import { CacheTable, CachesPending, NoCaches } from './CacheTable'
import { cachesQuery } from './queries'

/** The global caches of package managers and build tools, outside the projects. */
export function Caches() {
  const caches = useQuery({ ...cachesQuery, throwOnError: throwWhenEmpty })
  const start = useStartJobs()
  const { path: linked, ecosystem } = useSearch({ from: '/caches' })
  const navigate = useNavigate({ from: '/caches' })
  const shown = caches.data?.filter(
    (cache) => ecosystem === undefined || cache.ecosystem === ecosystem,
  )

  return (
    <section aria-labelledby="caches-h" className="grid content-start gap-4">
      <ViewHead id="caches-h" title="Tool caches">
        Global caches of package managers and build tools, outside your projects. When a tool has
        its own clean command, dclean runs it, because the tool knows what is still in use.
      </ViewHead>
      {ecosystem !== undefined && (
        <LinkedFilter onClear={() => void navigate({ search: {} })}>
          The caches of {ecoName(ecosystem)} only.
        </LinkedFilter>
      )}
      <Card className={caches.data?.length === 0 ? 'p-0' : 'p-4'}>
        {caches.isPending && <CachesPending />}
        {caches.data?.length === 0 && <NoCaches />}
        {shown !== undefined && caches.data !== undefined && caches.data.length > 0 && (
          <CacheTable
            caches={shown}
            current={linked ?? null}
            busy={start.isPending}
            onTrash={(path) => start.mutate([{ path, action: 'trash' }])}
            onRun={(path) => start.mutate([{ path, action: 'command' }])}
          />
        )}
      </Card>
    </section>
  )
}
