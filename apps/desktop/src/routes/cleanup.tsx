import { createFileRoute } from '@tanstack/react-router'

import { Cleanup } from '@/features/cleanup/Cleanup'
import { cleanupGuiLink } from '@/features/cleanup/gui-link'
import { candidatesQuery } from '@/features/cleanup/queries'

export const Route = createFileRoute('/cleanup')({
  staticData: {
    section: {
      id: 'cleanup',
      label: 'Cleanup',
      order: 3,
      count: candidatesQuery,
      guiLink: cleanupGuiLink,
    },
  },
  validateSearch: (search: Record<string, unknown>): { path?: string } =>
    typeof search.path === 'string' ? { path: search.path } : {},
  component: Cleanup,
})
