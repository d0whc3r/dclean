import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@dclean/ui/components/alert-dialog'

import { formatBytes, formatCount, sumSizes } from '@/lib/format'

/** The confirmation of a permanent delete. Move to Trash stays one click away. */
export function DeleteDialog({
  items,
  open,
  onClose,
  onTrash,
  onDelete,
}: {
  /** The items to delete; the text shows their number and total size. */
  items: readonly { size: number }[]
  open: boolean
  onClose: () => void
  onTrash: () => void
  onDelete: () => void
}) {
  return (
    <AlertDialog
      open={open}
      onOpenChange={(next) => {
        if (!next) {
          onClose()
        }
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Delete permanently?</AlertDialogTitle>
          <AlertDialogDescription>
            <span className="measured">{formatCount(items.length)}</span>{' '}
            {items.length === 1 ? 'folder' : 'folders'},{' '}
            <span className="measured">{formatBytes(sumSizes(items))}</span>. They skip the Trash
            and you cannot undo this. Move to Trash keeps a way back.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            variant="outline"
            onClick={() => {
              onTrash()
              onClose()
            }}
          >
            Move to Trash instead
          </AlertDialogAction>
          <AlertDialogAction
            variant="destructive"
            onClick={() => {
              onDelete()
              onClose()
            }}
          >
            Delete permanently
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
