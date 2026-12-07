import { createFileRoute } from '@tanstack/react-router'

import { Analysis } from '@/features/analysis/Analysis'

export const Route = createFileRoute('/analysis')({
  staticData: { section: { id: 'analysis', label: 'Analysis', order: 8 } },
  component: Analysis,
})
