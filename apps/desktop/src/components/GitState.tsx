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
import { useQuery } from '@tanstack/react-query'
import { GitBranch } from 'lucide-react'

import { PathText } from '@/components/data'
import { gitStateQuery } from '@/lib/git-state'

/**
 * The Git state of the folder at `path`, read when it shows: the work that a move to the Trash
 * would lose, and the checkout. Nothing shows while it loads or when the folder is not in a
 * checkout.
 */
export function GitStateNote({ path }: { path: string }) {
  const { data } = useQuery(gitStateQuery(path))
  if (data == null) {
    return null
  }
  const { work } = data
  return (
    <div
      role="note"
      aria-label="Git state"
      className="grid gap-1 rounded-lg border bg-muted px-3 py-2 text-sm"
    >
      <p className={work === null ? 'text-foreground/80' : 'text-primary'}>
        <GitBranch aria-hidden="true" className="me-1.5 inline size-3.5 align-[-2px]" />
        {work === null ? 'Git: no work to lose.' : `Git: ${work}.`}
      </p>
      <p className="text-xs text-muted-foreground">
        Checkout <PathText path={data.state.root} />
      </p>
    </div>
  )
}

/** The confirmation of Move to Trash for a folder with Git work: it names the path and the work. */
export function GitTrashDialog({
  path,
  work,
  onClose,
  onTrash,
}: {
  path: string
  /** The work that the move would lose; null while the dialog is closed. */
  work: string | null
  onClose: () => void
  onTrash: () => void
}) {
  return (
    <AlertDialog
      open={work !== null}
      onOpenChange={(next) => {
        if (!next) {
          onClose()
        }
      }}
    >
      {work !== null && (
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Move this folder with Git work to the Trash?</AlertDialogTitle>
            <AlertDialogDescription>
              <PathText path={path} />
              <br />
              It holds work that Git does not keep elsewhere: {work}. You can put it back from the
              Trash.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => {
                onClose()
                onTrash()
              }}
            >
              Move to Trash
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      )}
    </AlertDialog>
  )
}
