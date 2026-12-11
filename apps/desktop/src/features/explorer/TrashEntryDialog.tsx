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

import { PathText } from '@/components/data'
import { formatBytes, formatCount } from '@/lib/format'
import { useGitWork } from '@/lib/git-state'

import type { EntryInfo } from './findings'

/**
 * The confirmation of Move to Trash for an entry that no rule vouches for. It names the path, the
 * size, and the findings inside, which leave with it.
 */
export function TrashEntryDialog({
  info,
  onClose,
  onTrash,
}: {
  /** The entry to move; null while the dialog is closed. */
  info: EntryInfo | null
  onClose: () => void
  onTrash: (path: string) => void
}) {
  const kind = info?.entry.is_dir === false ? 'file' : 'folder'
  const findings = info?.findings.length ?? 0
  const git = useGitWork(info?.path ?? null)
  return (
    <AlertDialog
      open={info !== null}
      onOpenChange={(next) => {
        if (!next) {
          onClose()
        }
      }}
    >
      {info !== null && (
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              Move this {kind} to the Trash (
              <span className="measured">{formatBytes(info.entry.size)}</span>)?
            </AlertDialogTitle>
            <AlertDialogDescription>
              <PathText path={info.path} />
              <br />
              No rule checks this {kind}: make sure that no program needs it.
              {git.pending && ' Reading the Git state…'}
              {git.work !== null && ` Git: ${git.work}.`}
              {findings > 0 &&
                ` It holds ${formatCount(findings)} ${findings === 1 ? 'finding' : 'findings'}, which go with it.`}{' '}
              You can put it back from the Trash.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              disabled={git.pending}
              onClick={() => {
                onTrash(info.path)
                onClose()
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
