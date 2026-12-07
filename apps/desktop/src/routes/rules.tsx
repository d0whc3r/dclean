import { createFileRoute } from '@tanstack/react-router'

import { rulesQuery } from '@/features/rules/queries'
import { Rules } from '@/features/rules/Rules'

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
