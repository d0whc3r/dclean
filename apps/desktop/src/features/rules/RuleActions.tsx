import { api, type RuleView } from '@dclean/api'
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
import { Button, buttonVariants } from '@dclean/ui/components/button'
import { Popover, PopoverContent, PopoverTrigger } from '@dclean/ui/components/popover'
import { Ellipsis } from 'lucide-react'
import { useState } from 'react'
import { toast } from 'sonner'

import type { EditorMode } from './draft'
import { useRuleChange } from './rule-actions'

export type OnEdit = (rule: RuleView, mode: EditorMode) => void

/** The words of the removal of a rule file, by origin. */
const REMOVAL = {
  override: { verb: 'Reset to built-in', title: 'Reset', done: 'is the built-in rule again' },
  custom: { verb: 'Delete', title: 'Delete', done: 'is deleted' },
  proposed: { verb: 'Discard', title: 'Discard', done: 'is discarded' },
} as const

async function copyToml(id: string) {
  try {
    await navigator.clipboard.writeText(await api.exportRules([id]))
    toast(`Copied the TOML of the rule ${id}.`)
  } catch (error) {
    toast(`The TOML was not copied: ${error instanceof Error ? error.message : String(error)}`)
  }
}

/** How a rule file goes away, or undefined for a rule that dclean did not write. */
function removalOf(rule: RuleView) {
  return rule.origin === 'builtin' || rule.origin === 'package' || rule.origin === 'external'
    ? undefined
    : REMOVAL[rule.origin]
}

/**
 * The actions of one rule: edit, duplicate, copy TOML, approve, and reset, delete, or discard.
 * The table owns the removal dialog: a virtual row leaves the DOM, and the dialog must outlive it.
 */
export function RuleActions({
  rule,
  onEdit,
  onRemove,
}: {
  rule: RuleView
  onEdit: OnEdit
  onRemove: (rule: RuleView) => void
}) {
  const [open, setOpen] = useState(false)
  const removal = removalOf(rule)
  const approve = useRuleChange(api.approveRule, (id) => `The rule ${id} is on.`)
  const item = (label: string, run: () => void) => (
    <Button
      variant="ghost"
      size="sm"
      className="justify-start"
      onClick={() => {
        setOpen(false)
        run()
      }}
    >
      {label}
    </Button>
  )
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        className={buttonVariants({ variant: 'ghost', size: 'icon-sm' })}
        aria-label={`Actions of the rule ${rule.name}`}
      >
        <Ellipsis aria-hidden="true" />
      </PopoverTrigger>
      <PopoverContent className="grid w-48 gap-0.5 p-1">
        {rule.origin === 'proposed' &&
          item('Approve', () =>
            approve.mutate(rule.id, {
              onError: (e) => {
                toast(`Not approved: ${e.message}`)
              },
            }),
          )}
        {(rule.origin === 'custom' || rule.origin === 'override') &&
          item('Edit', () => onEdit(rule, 'edit'))}
        {item('Duplicate', () => onEdit(rule, 'copy'))}
        {item('Copy TOML', () => void copyToml(rule.id))}
        {removal !== undefined && item(removal.verb, () => onRemove(rule))}
      </PopoverContent>
    </Popover>
  )
}

/** Asks before it resets, deletes, or discards the file of `rule`. */
export function RemoveDialog({ rule, onClose }: { rule: RuleView; onClose: () => void }) {
  const removal = removalOf(rule) ?? REMOVAL.custom
  const remove = useRuleChange(api.deleteRule, (id) => `The rule ${id} ${removal.done}.`)
  return (
    <AlertDialog
      open
      onOpenChange={(next) => {
        if (!next) {
          onClose()
        }
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            {removal.title} the rule {rule.name} ({rule.id})?
          </AlertDialogTitle>
          <AlertDialogDescription>
            dclean removes its file rules.d/{rule.file}.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            onClick={() =>
              remove.mutate(rule.id, {
                onError: (e) => {
                  toast(`Not removed: ${e.message}`)
                },
              })
            }
          >
            {removal.verb}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
