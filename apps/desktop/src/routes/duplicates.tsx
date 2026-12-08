import { createFileRoute } from '@tanstack/react-router'

import { Duplicates } from '@/features/duplicates/Duplicates'

export const Route = createFileRoute('/duplicates')({
  staticData: { section: { id: 'duplicates', label: 'Duplicates', order: 10 } },
  component: Duplicates,
})
