import { Button } from '@dclean/ui/components/button'
import { Trash2 } from 'lucide-react'

import { formatBytes, formatCount, sumSizes } from '@/lib/format'

/** The bar under the list while items are selected, with the actions for all of them. */
export function SelectionBar({
  items,
  busy,
  onClear,
  onDelete,
  onTrash,
}: {
  /** The items to delete; the text shows their number and total size. */
  items: readonly { size: number }[]
  busy: boolean
  onClear: () => void
  onDelete: () => void
  onTrash: () => void
}) {
  return (
    <div className="sticky bottom-4 z-[200] flex items-center justify-between gap-4 rounded-xl border border-input bg-muted py-3 ps-4 pe-3">
      <p role="status">
        <span className="measured">{formatCount(items.length)}</span> selected,{' '}
        <span className="measured">{formatBytes(sumSizes(items))}</span>
      </p>
      <div className="flex gap-2">
        <Button variant="ghost" onClick={onClear}>
          Clear
        </Button>
        <Button variant="destructive" disabled={busy} onClick={onDelete}>
          Delete permanently
        </Button>
        <Button variant="default" disabled={busy} onClick={onTrash}>
          <Trash2 aria-hidden="true" />
          Move to Trash
        </Button>
      </div>
    </div>
  )
}
