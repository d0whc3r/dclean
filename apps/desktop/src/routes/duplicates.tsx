import { createFileRoute } from '@tanstack/react-router'

import { DuplicatesRoute } from '@/features/duplicates/DuplicatesRoute'
import { duplicatesSearch } from '@/lib/links'

export const Route = createFileRoute('/duplicates')({
  staticData: { section: { id: 'duplicates', label: 'Duplicates', order: 10 } },
  validateSearch: duplicatesSearch,
  component: DuplicatesRoute,
})
