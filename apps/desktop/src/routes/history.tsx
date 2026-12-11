import { createFileRoute } from '@tanstack/react-router'

import { History } from '@/features/history/History'
import { historySearch } from '@/lib/links'

export const Route = createFileRoute('/history')({
  staticData: { section: { id: 'history', label: 'History', order: 8, docs: 'guides/history/' } },
  validateSearch: historySearch,
  component: History,
})
