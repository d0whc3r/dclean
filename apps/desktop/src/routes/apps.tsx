import { createFileRoute } from '@tanstack/react-router'

import { Apps } from '@/features/apps/Apps'
import { appsQuery } from '@/features/apps/queries'

export const Route = createFileRoute('/apps')({
  staticData: { section: { id: 'apps', label: 'Apps', order: 5, count: appsQuery } },
  validateSearch: (search: Record<string, unknown>): { path?: string } =>
    typeof search.path === 'string' ? { path: search.path } : {},
  component: Apps,
})
