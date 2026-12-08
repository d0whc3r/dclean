import { createFileRoute } from '@tanstack/react-router'

import { Caches } from '@/features/caches/Caches'
import { DockerPanel } from '@/features/caches/DockerStorage'
import { cachesQuery } from '@/features/caches/queries'
import { cachesSearch } from '@/lib/links'

export const Route = createFileRoute('/caches')({
  staticData: {
    section: {
      id: 'caches',
      label: 'Tool caches',
      order: 4,
      count: cachesQuery,
    },
  },
  validateSearch: cachesSearch,
  component: () => (
    <div className="grid content-start gap-4">
      <Caches />
      <DockerPanel />
    </div>
  ),
})
