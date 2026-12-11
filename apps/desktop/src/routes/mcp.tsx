import { createFileRoute } from '@tanstack/react-router'

import { Mcp } from '@/features/mcp/Mcp'

export const Route = createFileRoute('/mcp')({
  staticData: { section: { id: 'mcp', label: 'MCP', order: 11, docs: 'guides/mcp/' } },
  component: Mcp,
})
