import { createFileRoute } from '@tanstack/react-router'

import { rulesQuery } from '@/features/rules/queries'
import { Rules } from '@/features/rules/Rules'
import { querySearch } from '@/lib/links'

export const Route = createFileRoute('/rules')({
  staticData: {
    section: {
      id: 'rules',
      label: 'Rules',
      order: 6,
      count: rulesQuery,
    },
  },
  validateSearch: querySearch,
  component: Rules,
})
