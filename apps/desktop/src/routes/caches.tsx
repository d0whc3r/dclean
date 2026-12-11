import { createFileRoute } from '@tanstack/react-router'

import { Caches } from '@/features/caches/Caches'
import { cachesQuery } from '@/features/caches/queries'
import { cachesSearch } from '@/lib/links'

export const Route = createFileRoute('/caches')({
  staticData: {
    section: {
      id: 'caches',
      label: 'Tool caches',
      order: 4,
      docs: 'guides/tool-caches/',
      count: cachesQuery,
    },
  },
  validateSearch: cachesSearch,
  component: Caches,
})
