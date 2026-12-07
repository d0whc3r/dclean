import { createFileRoute } from '@tanstack/react-router'

import { Explorer } from '@/features/explorer/Explorer'

export const Route = createFileRoute('/explorer')({
  staticData: { section: { id: 'explorer', label: 'Explorer', order: 2 } },
  validateSearch: (search: Record<string, unknown>): { node?: number } => {
    const node = Number(search.node)
    return Number.isInteger(node) && node >= 0 ? { node } : {}
  },
  component: Explorer,
})
