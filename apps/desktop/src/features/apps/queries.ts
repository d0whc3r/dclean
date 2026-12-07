import { api } from '@dclean/api'
import { queryOptions } from '@tanstack/react-query'

export const appsQuery = queryOptions({ queryKey: ['apps'], queryFn: () => api.listApps() })

/** The sizes of the apps. The first read measures every app, so it is slow; the app caches them. */
export const appSizesQuery = queryOptions({
  queryKey: ['apps', 'sizes'],
  queryFn: () => api.appSizes(),
})

/** The dry run of the uninstall of an app. Its key starts with `apps`, so an uninstall job reads it again. */
export function planQuery(id: string) {
  return queryOptions({ queryKey: ['apps', 'plan', id], queryFn: () => api.planUninstall(id) })
}
