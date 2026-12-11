import { createFileRoute } from '@tanstack/react-router'

import { DuplicatesRoute } from '@/features/duplicates/DuplicatesRoute'
import { duplicatesSearch } from '@/lib/links'

export const Route = createFileRoute('/duplicates')({
  staticData: {
    section: { id: 'duplicates', label: 'Duplicates', order: 10, docs: 'guides/duplicates/' },
  },
  validateSearch: duplicatesSearch,
  component: DuplicatesRoute,
})
