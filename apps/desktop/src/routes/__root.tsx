import type { QueryClient } from '@tanstack/react-query'
import { createRootRouteWithContext } from '@tanstack/react-router'

import { AppShell } from '@/features/shell/AppShell'
import { NotFound, RootError } from '@/features/shell/ErrorPages'

interface RouterContext {
  queryClient: QueryClient
}

export const Route = createRootRouteWithContext<RouterContext>()({
  component: AppShell,
  errorComponent: RootError,
  notFoundComponent: NotFound,
})
