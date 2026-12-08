import type { Candidate } from '@dclean/api'
import { useState } from 'react'

import type { useCandidateActions } from '@/features/cleanup/clean-actions'
import { DeleteDialog } from '@/features/cleanup/DeleteDialog'
import { SelectionBar } from '@/features/cleanup/SelectionBar'

/**
 * The selection bar of Cleanup for the findings of the selected rows, and its confirmation of a
 * permanent delete. A row leaves the selection once each of its findings is queued or excluded.
 */
export function ExplorerSelection({
  items,
  actions,
  onClear,
}: {
  items: Candidate[]
  actions: ReturnType<typeof useCandidateActions>
  onClear: () => void
}) {
  const [deleting, setDeleting] = useState<Candidate[]>([])
  return (
    <>
      {items.length > 0 && (
        <SelectionBar
          items={items}
          busy={actions.busy}
          onClear={onClear}
          onDelete={() => setDeleting(items)}
          onTrash={() => actions.cleanItems(items, 'trash')}
          onRunCommands={() => actions.cleanItems(items, 'command')}
          onPreferCommands={() => actions.cleanPreferCommand(items, 'trash')}
          onIgnore={() => actions.ignore(items)}
          onProtect={(projects) => actions.protect(items, projects)}
        />
      )}
      <DeleteDialog
        open={deleting.length > 0}
        items={deleting}
        onClose={() => setDeleting([])}
        onTrash={() => actions.cleanItems(deleting, 'trash')}
        onDelete={() => actions.cleanItems(deleting, 'delete')}
      />
    </>
  )
}
