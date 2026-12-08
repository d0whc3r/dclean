import {
  api,
  type AppSize,
  type AppsEnded,
  type AppsProgress,
  type InstalledApp,
} from '@dclean/api'
import { queryOptions, useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query'
import { useEffect } from 'react'

import { throwWhenEmpty } from '@/lib/section-queries'

/** One read of the installed apps: what the events of `startApps` brought so far. */
export interface AppsRun {
  /** The app folders that the run reads. */
  folders: string[]
  apps: InstalledApp[]
  sizes: AppSize[]
  progress: AppsProgress | null
  /** `Date.now()` when the run started. */
  startedAt: number
  /** null while the run goes on. */
  ended: AppsEnded | null
}

const RUN_KEY = ['apps', 'run']

function update(queryClient: QueryClient, change: (run: AppsRun) => AppsRun) {
  queryClient.setQueryData<AppsRun | null>(RUN_KEY, (run) => (run ? change(run) : run))
}

/** Writes each event of the read of the apps into the run. */
function follow(queryClient: QueryClient): () => void {
  const stops = [
    // The rows of the last read stay until the new list comes, so an open plan stays open.
    api.onAppsEvent('apps_started', (folders) => {
      queryClient.setQueryData<AppsRun | null>(RUN_KEY, (last) => ({
        folders,
        apps: last?.apps ?? [],
        sizes: last?.sizes ?? [],
        progress: null,
        startedAt: Date.now(),
        ended: null,
      }))
    }),
    api.onAppsEvent('apps_found', ({ apps, sizes }) =>
      update(queryClient, (r) => ({ ...r, apps, sizes })),
    ),
    api.onAppsEvent('apps_progress', (progress) =>
      update(queryClient, (r) => ({
        ...r,
        progress,
        sizes: [...r.sizes.filter((s) => s.path !== progress.size.path), progress.size],
      })),
    ),
    api.onAppsEvent('apps_ended', (ended) => update(queryClient, (r) => ({ ...r, ended }))),
  ]
  return () => {
    for (const stop of stops) {
      stop()
    }
  }
}

/**
 * Starts a read of the apps on each visit and follows its events, so the table grows as the apps
 * come. Its key starts with `apps`, so an uninstall job starts a new read. null until the first
 * event.
 */
export function useAppsRun() {
  const queryClient = useQueryClient()
  // The listeners come first, so they see the first event of the read.
  useEffect(() => follow(queryClient), [queryClient])
  return useQuery(
    queryOptions({
      queryKey: RUN_KEY,
      queryFn: async () => {
        await api.startApps()
        // The events can come before the answer: keep what they brought.
        return queryClient.getQueryData<AppsRun | null>(RUN_KEY) ?? null
      },
      staleTime: Infinity,
      refetchOnMount: 'always',
      throwOnError: throwWhenEmpty,
    }),
  )
}
