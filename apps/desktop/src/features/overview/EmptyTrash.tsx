import type { TrashStatus } from '@dclean/api'
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from '@dclean/ui/components/alert-dialog'
import { buttonVariants } from '@dclean/ui/components/button'

import { formatBytes, formatCount } from '@/lib/format'
import { useStartJobs } from '@/lib/job-queries'

import { EMPTY_TRASH_ID } from './parts'

/**
 * The Empty Trash button, with a confirmation that names the size and the item count, or a note
 * when dclean cannot read the Trash.
 */
export function EmptyTrash({ trash }: { trash: TrashStatus }) {
  if (!trash.accessible) {
    return (
      <p className="basis-full text-sm text-muted-foreground">
        dclean cannot read the Trash. On macOS, give the app Full Disk Access in System Settings,
        Privacy &amp; Security.
      </p>
    )
  }
  if (trash.items === 0) {
    return null
  }
  const items = trash.items === 1 ? 'item' : 'items'
  return (
    <AlertDialog>
      <AlertDialogTrigger id={EMPTY_TRASH_ID} className={buttonVariants({ variant: 'outline' })}>
        Empty Trash
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            Empty Trash (<span className="measured">{formatBytes(trash.bytes)}</span>,{' '}
            <span className="measured">{formatCount(trash.items)}</span> {items})?
          </AlertDialogTitle>
          <AlertDialogDescription>
            The items in the Trash are deleted for good. You cannot undo this.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <ConfirmFooter />
      </AlertDialogContent>
    </AlertDialog>
  )
}

/** The buttons of the open dialog; the job hook runs only while the dialog shows. */
function ConfirmFooter() {
  const start = useStartJobs()
  return (
    <AlertDialogFooter>
      <AlertDialogCancel>Cancel</AlertDialogCancel>
      <AlertDialogAction
        variant="destructive"
        onClick={() => start.mutate([{ path: '', action: 'empty_trash' }])}
      >
        Empty Trash
      </AlertDialogAction>
    </AlertDialogFooter>
  )
}
