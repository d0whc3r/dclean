import { api } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { useMutation } from '@tanstack/react-query'
import { FilePlus } from 'lucide-react'
import { useState } from 'react'
import { toast } from 'sonner'

import { draftFromCacheRule } from './draft'
import { RuleEditor, type Editing } from './RuleEditor'

/**
 * "New rule from this folder": the rule editor with the draft cache rule of the folder at `path`.
 * Only Save in the editor writes the rule.
 */
export function NewRuleFromFolder({
  path,
  variant = 'outline',
  className,
}: {
  path: string
  variant?: 'outline' | 'ghost'
  className?: string
}) {
  const [editing, setEditing] = useState<Editing | null>(null)
  const draft = useMutation({
    mutationFn: api.ruleDraftFrom,
    onSuccess: (rule) => setEditing({ draft: draftFromCacheRule(rule), mode: 'new' }),
    onError: (error) => {
      toast(`No rule from ${path}: ${error.message}`)
    },
  })
  return (
    <>
      <Button
        variant={variant}
        className={className}
        disabled={draft.isPending}
        onClick={() => draft.mutate(path)}
      >
        <FilePlus aria-hidden="true" />
        New rule from this folder
      </Button>
      <RuleEditor editing={editing} onClose={() => setEditing(null)} />
    </>
  )
}
