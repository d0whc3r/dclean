import { createFileRoute } from '@tanstack/react-router'

import { Overview } from '@/features/overview/Overview'

export const Route = createFileRoute('/')({
  staticData: { section: { id: 'overview', label: 'Overview', order: 1, docs: 'guides/desktop/' } },
  component: Overview,
})
