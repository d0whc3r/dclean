import { createFileRoute } from '@tanstack/react-router'

import { Explorer } from '@/features/explorer/Explorer'
import { explorerSearch } from '@/lib/links'

export const Route = createFileRoute('/explorer')({
  staticData: { section: { id: 'explorer', label: 'Explorer', order: 2 } },
  validateSearch: explorerSearch,
  component: Explorer,
})
