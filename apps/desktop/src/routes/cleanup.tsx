import { createFileRoute } from '@tanstack/react-router'

import { Cleanup } from '@/features/cleanup/Cleanup'

export const Route = createFileRoute('/cleanup')({
  validateSearch: (search: Record<string, unknown>): { path?: string } =>
    typeof search.path === 'string' ? { path: search.path } : {},
  component: Cleanup,
})
