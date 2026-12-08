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

import { describe, type Change } from './exclusions'

/** The confirm step of a change: what it does, then Save or Remove. */
export function ConfirmChange({
  change,
  onClose,
  onConfirm,
}: {
  change: Change
  onClose: () => void
  onConfirm: () => void
}) {
  const { title, note } = describe(change)
  return (
    <AlertDialog
      open
      onOpenChange={(open) => {
        if (!open) {
          onClose()
        }
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{title}</AlertDialogTitle>
          <AlertDialogDescription>{note}</AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            variant={change.to === null ? 'destructive' : 'default'}
            onClick={onConfirm}
          >
            {change.to === null ? 'Remove' : 'Save'}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
