import type { Worktree } from '@dclean/api'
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
import { Button } from '@dclean/ui/components/button'
import { Checkbox } from '@dclean/ui/components/checkbox'
import { Trash2 } from 'lucide-react'
import { useState } from 'react'

import { PathText } from '@/components/data'
import { SelectionDock } from '@/components/SelectionDock'
import { formatBytes, formatCount, sumSizes } from '@/lib/format'

/**
 * The confirmation of a worktree removal: each worktree with the evidence of its state, and the
 * removal of the local branches, off until the user ticks it.
 */
export function WorktreeDialog({
  items,
  onClose,
  onRemove,
}: {
  items: readonly Worktree[]
  onClose: () => void
  onRemove: (deleteBranch: boolean) => void
}) {
  const [deleteBranch, setDeleteBranch] = useState(false)
  return (
    <AlertDialog
      open={items.length > 0}
      onOpenChange={(next) => {
        if (!next) {
          setDeleteBranch(false)
          onClose()
        }
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Remove finished worktrees?</AlertDialogTitle>
          <AlertDialogDescription>
            <span className="measured">{formatCount(items.length)}</span>{' '}
            {items.length === 1 ? 'worktree' : 'worktrees'},{' '}
            <span className="measured">{formatBytes(sumSizes(items))}</span>. dclean checks each
            state again, then runs git worktree remove, which refuses changes and untracked files.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <ul aria-label="Evidence" className="grid max-h-64 gap-2 overflow-y-auto text-sm">
          {items.map((w) => (
            <li key={w.path} className="grid gap-0.5">
              <PathText path={w.path} />
              <span className="text-muted-foreground">{w.evidence}</span>
            </li>
          ))}
        </ul>
        <label className="flex items-center gap-2 text-sm">
          <Checkbox
            // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
            checked={deleteBranch}
            onCheckedChange={(checked) => setDeleteBranch(checked)}
          />
          Also delete each local branch with git branch -d, which keeps a branch that is not merged
        </label>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            onClick={() => {
              onRemove(deleteBranch)
              setDeleteBranch(false)
              onClose()
            }}
          >
            Remove worktrees
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

/**
 * The selection bar of the worktree table while finished worktrees are selected, and the
 * confirmation that its Remove button opens.
 */
export function WorktreeSelection({
  chosen,
  onClear,
  onRemove,
}: {
  /** The selected finished worktrees. */
  chosen: readonly Worktree[]
  onClear: () => void
  onRemove: (paths: string[], deleteBranch: boolean) => void
}) {
  const [confirming, setConfirming] = useState<readonly Worktree[]>([])
  return (
    <>
      {chosen.length > 0 && (
        <SelectionDock
          onClear={onClear}
          status={
            <p role="status" className="text-sm">
              <span className="measured">{formatCount(chosen.length)}</span> selected,{' '}
              <span className="measured">{formatBytes(sumSizes(chosen))}</span> on disk
            </p>
          }
        >
          <Button size="sm" onClick={() => setConfirming(chosen)}>
            <Trash2 aria-hidden="true" />
            Remove {formatCount(chosen.length)} selected
          </Button>
        </SelectionDock>
      )}
      <WorktreeDialog
        items={confirming}
        onClose={() => setConfirming([])}
        onRemove={(deleteBranch) =>
          onRemove(
            confirming.map((w) => w.path),
            deleteBranch,
          )
        }
      />
    </>
  )
}
