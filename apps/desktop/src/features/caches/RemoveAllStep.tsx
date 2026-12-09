import {
  AlertDialogAction,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@dclean/ui/components/alert-dialog'

import { FOR_GOOD } from './items'

/** The second confirmation of the dialog: the `remove_all` command of one table, as the rule has it. */
export function RemoveAllStep({
  name,
  ruleName,
  command,
  onCancel,
  onConfirm,
}: {
  name: string
  ruleName: string
  command: string
  onCancel: () => void
  onConfirm: () => void
}) {
  return (
    <>
      <AlertDialogHeader>
        <AlertDialogTitle>
          Remove all {name}s of {ruleName}
        </AlertDialogTitle>
        <AlertDialogDescription>dclean runs this command.</AlertDialogDescription>
      </AlertDialogHeader>
      <div className="flex min-w-0 flex-col gap-2 text-sm">
        <code className="block rounded bg-muted px-2 py-1 text-xs wrap-anywhere">{command}</code>
        <p>{FOR_GOOD}</p>
      </div>
      <AlertDialogFooter>
        <AlertDialogAction variant="outline" onClick={onCancel}>
          Cancel
        </AlertDialogAction>
        <AlertDialogAction variant="destructive" onClick={onConfirm}>
          Remove all
        </AlertDialogAction>
      </AlertDialogFooter>
    </>
  )
}
