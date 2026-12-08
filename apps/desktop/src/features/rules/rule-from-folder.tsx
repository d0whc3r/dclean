import { api } from '@dclean/api'
import { useMutation } from '@tanstack/react-query'
import { useState } from 'react'
import { toast } from 'sonner'

import { draftFromCacheRule } from './draft'
import { RuleEditor, type Editing } from './RuleEditor'

/**
 * Opens the rule editor with the draft cache rule of a folder: `start(path)` reads the draft, and
 * `editor` is the editor to render. Only Save in the editor writes the rule.
 */
export function useRuleFromFolder() {
  const [editing, setEditing] = useState<Editing | null>(null)
  const draft = useMutation({
    mutationFn: api.ruleDraftFrom,
    onSuccess: (rule) => setEditing({ draft: draftFromCacheRule(rule), mode: 'new' }),
    onError: (error, path) => {
      toast(`No rule from ${path}: ${error.message}`)
    },
  })
  return {
    start: (path: string) => draft.mutate(path),
    pending: draft.isPending,
    editor: <RuleEditor editing={editing} onClose={() => setEditing(null)} />,
  }
}
