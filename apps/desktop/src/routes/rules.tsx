import { createFileRoute } from '@tanstack/react-router'

import { Rules } from '@/features/rules/Rules'
import { rulesQuery } from '@/lib/queries'

export const Route = createFileRoute('/rules')({
  staticData: {
    section: {
      id: 'rules',
      label: 'Rules',
      order: 5,
      count: rulesQuery,
    },
  },
  component: Rules,
})
