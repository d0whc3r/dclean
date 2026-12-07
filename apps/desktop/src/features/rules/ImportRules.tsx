import { api } from '@dclean/api'
import { Button, buttonVariants } from '@dclean/ui/components/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@dclean/ui/components/dialog'
import { useState } from 'react'

import { useRuleChange } from './rule-actions'

/** Pastes the TOML of one or more rules and saves each one to rules.d. */
export function ImportRules() {
  const [open, setOpen] = useState(false)
  const [text, setText] = useState('')
  const save = useRuleChange(
    api.importRules,
    () => 'Imported the rules. Rescan to see what they find.',
  )
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger className={buttonVariants({ variant: 'outline' })}>Import TOML</DialogTrigger>
      <DialogContent className="sm:max-w-xl">
        <form
          className="grid gap-4"
          onSubmit={(event) => {
            event.preventDefault()
            save.mutate(text, {
              onSuccess: () => {
                setText('')
                setOpen(false)
              },
            })
          }}
        >
          <DialogHeader>
            <DialogTitle>Import rules</DialogTitle>
            <DialogDescription>
              Paste one or more [[rule]] tables, as in a file of rules.d. dclean checks every rule
              before it saves the first one.
            </DialogDescription>
          </DialogHeader>
          <textarea
            aria-label="Rule TOML"
            className="min-h-48 w-full rounded-lg border border-input bg-transparent p-2.5 font-mono text-sm outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 dark:bg-input/30"
            value={text}
            onChange={(event) => setText(event.target.value)}
          />
          {save.isError && (
            <p role="alert" className="m-0 text-sm text-destructive">
              Nothing was imported: {save.error.message}
            </p>
          )}
          <DialogFooter>
            <Button type="submit" disabled={text.trim() === '' || save.isPending}>
              Import
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
