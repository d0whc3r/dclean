import { api } from '@dclean/api'
import { queryOptions } from '@tanstack/react-query'

export const appsQuery = queryOptions({ queryKey: ['apps'], queryFn: () => api.listApps() })

/** The dry run of the uninstall of an app. Its key starts with `apps`, so an uninstall job reads it again. */
export function planQuery(id: string) {
  return queryOptions({ queryKey: ['apps', 'plan', id], queryFn: () => api.planUninstall(id) })
}
