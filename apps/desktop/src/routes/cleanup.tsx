import { createFileRoute } from '@tanstack/react-router'

import { Cleanup } from '@/features/cleanup/Cleanup'
import { cleanupGuiLink } from '@/features/cleanup/gui-link'
import { candidatesQuery } from '@/features/cleanup/queries'
import { cleanupSearch } from '@/lib/links'

export const Route = createFileRoute('/cleanup')({
  staticData: {
    section: {
      id: 'cleanup',
      label: 'Cleanup',
      order: 3,
      docs: 'getting-started/first-cleanup/',
      count: candidatesQuery,
      guiLink: cleanupGuiLink,
    },
  },
  validateSearch: cleanupSearch,
  component: Cleanup,
})
