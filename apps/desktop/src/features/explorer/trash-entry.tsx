import { useState } from 'react'

import { useStartJobs } from '@/lib/job-queries'

import type { EntryInfo } from './findings'
import { TrashEntryDialog } from './TrashEntryDialog'

/** `confirm` opens the confirmation for an entry; `dialog` renders it and starts its `entry` job. */
export function useTrashEntry() {
  const start = useStartJobs()
  const [info, setInfo] = useState<EntryInfo | null>(null)
  const dialog = (
    <TrashEntryDialog
      info={info}
      onClose={() => setInfo(null)}
      onTrash={(path) => start.mutate([{ path, action: 'entry' }])}
    />
  )
  return { confirm: setInfo, dialog }
}
