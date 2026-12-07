import { createFileRoute } from '@tanstack/react-router'

import { History } from '@/features/history/History'

export const Route = createFileRoute('/history')({
  staticData: { section: { id: 'history', label: 'History', order: 7 } },
  component: History,
})
