import { api } from '@dclean/api'
import { queryOptions } from '@tanstack/react-query'

import { throwWhenEmpty } from '@/lib/section-queries'

/** `dclean mcp` is another process, so the tab reads its calls again while it is in view. */
const POLL = {
  staleTime: 0,
  refetchInterval: 3000,
  refetchIntervalInBackground: false,
  throwOnError: throwWhenEmpty,
} as const

/** The `[mcp]` settings, the registration command, and whether the GUI link answers. */
export const mcpStatusQuery = queryOptions({
  queryKey: ['mcp_status'],
  queryFn: () => api.mcpStatus(),
  ...POLL,
})

export const mcpStatsQuery = queryOptions({
  queryKey: ['mcp_stats'],
  queryFn: () => api.mcpStats(),
  ...POLL,
})

export const mcpCallsQuery = queryOptions({
  queryKey: ['mcp_calls'],
  queryFn: () => api.mcpCalls(),
  ...POLL,
})

/** The MCP clients and what dclean finds in their config files; read again after a write. */
export const mcpClientsQuery = queryOptions({
  queryKey: ['mcp_clients'],
  queryFn: () => api.mcpClients(),
  throwOnError: throwWhenEmpty,
})
