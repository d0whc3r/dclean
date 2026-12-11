import { createFileRoute } from '@tanstack/react-router'

import { Protected } from '@/features/protected/Protected'

export const Route = createFileRoute('/protected')({
  staticData: {
    section: { id: 'protected', label: 'Protected', order: 7, docs: 'guides/protect-and-ignore/' },
  },
  component: Protected,
})
