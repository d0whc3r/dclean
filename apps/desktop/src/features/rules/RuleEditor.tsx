import { api } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@dclean/ui/components/dialog'
import { useState } from 'react'

import { ruleFromDraft, splitList, type Draft, type EditorMode } from './draft'
import { useRuleChange } from './rule-actions'
import { RuleFields } from './RuleFields'
import { RulePreview } from './RulePreview'

export interface Editing {
  draft: Draft
  mode: EditorMode
}

const TITLE: Record<EditorMode, string> = {
  new: 'New rule',
  edit: 'Edit rule',
  copy: 'Duplicate rule',
}

/** The rule editor: the fields, a live preview, and Save, which writes `rules.d/<id>.toml`. */
export function RuleEditor({ editing, onClose }: { editing: Editing | null; onClose: () => void }) {
  return (
    <Dialog
      open={editing !== null}
      onOpenChange={(open) => {
        if (!open) {
          onClose()
        }
      }}
    >
      <DialogContent className="max-h-[90dvh] overflow-y-auto sm:max-w-2xl">
        {editing !== null && <EditorBody editing={editing} onClose={onClose} />}
      </DialogContent>
    </Dialog>
  )
}

function EditorBody({ editing, onClose }: { editing: Editing; onClose: () => void }) {
  const [draft, setDraft] = useState(editing.draft)
  const save = useRuleChange(
    api.saveRule,
    (rule) => `Saved the rule ${rule.id}. Rescan to see what it finds.`,
  )
  const rule = ruleFromDraft(draft)
  return (
    <form
      className="grid gap-4"
      onSubmit={(event) => {
        event.preventDefault()
        save.mutate(rule, { onSuccess: onClose })
      }}
    >
      <DialogHeader>
        <DialogTitle>{TITLE[editing.mode]}</DialogTitle>
        <DialogDescription>
          dclean writes the rule to rules.d/{rule.id === '' ? '<id>' : rule.id}.toml in the config
          folder.
        </DialogDescription>
      </DialogHeader>
      <RuleFields
        draft={draft}
        set={(patch) => setDraft((current) => ({ ...current, ...patch }))}
        idLocked={editing.mode === 'edit'}
      />
      <RulePreview
        rule={rule}
        onUsePortable={(path, portable) =>
          setDraft((current) => ({
            ...current,
            paths: splitList(current.paths)
              .map((entry) => (entry === path ? portable : entry))
              .join('\n'),
          }))
        }
      />
      {save.isError && (
        <p role="alert" className="m-0 text-sm text-destructive">
          The rule was not saved: {save.error.message}
        </p>
      )}
      <DialogFooter>
        <Button type="button" variant="outline" onClick={onClose}>
          Cancel
        </Button>
        <Button type="submit" disabled={save.isPending}>
          Save rule
        </Button>
      </DialogFooter>
    </form>
  )
}
