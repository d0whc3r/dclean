import { createFileRoute } from '@tanstack/react-router'

import { Cleanup } from '@/features/cleanup/Cleanup'
import { candidatesQuery } from '@/lib/queries'

export const Route = createFileRoute('/cleanup')({
  staticData: {
    section: {
      id: 'cleanup',
      label: 'Cleanup',
      order: 3,
      count: candidatesQuery,
    },
  },
  validateSearch: (search: Record<string, unknown>): { path?: string } =>
    typeof search.path === 'string' ? { path: search.path } : {},
  component: Cleanup,
})
