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

import { formatBytes, formatCount } from '@/lib/format'

/** The confirmation of a permanent delete. Move to Trash stays one click away. */
export function DeleteDialog({
  count,
  bytes,
  open,
  onClose,
  onTrash,
  onDelete,
}: {
  count: number
  bytes: number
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
            <span className="measured">{formatCount(count)}</span>{' '}
            {count === 1 ? 'folder' : 'folders'},{' '}
            <span className="measured">{formatBytes(bytes)}</span>. They skip the Trash and you
            cannot undo this. Move to Trash keeps a way back.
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
