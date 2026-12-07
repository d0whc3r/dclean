import { createFileRoute } from '@tanstack/react-router'

import { Caches } from '@/features/caches/Caches'
import { cachesQuery } from '@/features/caches/queries'

export const Route = createFileRoute('/caches')({
  staticData: {
    section: {
      id: 'caches',
      label: 'Tool caches',
      order: 4,
      count: cachesQuery,
    },
  },
  component: Caches,
})
