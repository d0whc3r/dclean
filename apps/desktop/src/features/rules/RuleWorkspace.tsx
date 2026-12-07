import type { RuleView } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { useCallback, useState } from 'react'

import { blankDraft, draftFromRule, type EditorMode } from './draft'
import { NO_FILTER, type RuleFilter } from './filters'
import { ImportRules } from './ImportRules'
import { RuleEditor, type Editing } from './RuleEditor'
import { RuleTabs } from './RuleTabs'

/** The rules table with its filters, New rule, Import TOML, the proposals banner, and the editor. */
export function RuleWorkspace({ rules }: { rules: RuleView[] }) {
  const [filter, setFilter] = useState<RuleFilter>(NO_FILTER)
  const [editing, setEditing] = useState<Editing | null>(null)
  const onEdit = useCallback(
    (rule: RuleView, mode: EditorMode) => setEditing({ draft: draftFromRule(rule, mode), mode }),
    [],
  )
  const proposed = rules.filter((rule) => rule.origin === 'proposed').length
  return (
    <>
      <div className="flex flex-wrap gap-2">
        <Button onClick={() => setEditing({ draft: blankDraft(), mode: 'new' })}>New rule</Button>
        <ImportRules />
      </div>
      {proposed > 0 && (
        <div
          role="status"
          className="flex flex-wrap items-center gap-3 rounded-xl border border-primary/40 bg-primary/10 p-4"
        >
          <span className="me-auto">
            <span className="measured">{proposed}</span> {proposed === 1 ? 'rule' : 'rules'}{' '}
            proposed by an AI client {proposed === 1 ? 'waits' : 'wait'} for review. A proposed rule
            stays off until you approve it.
          </span>
          <Button variant="outline" onClick={() => setFilter({ ...NO_FILTER, origin: 'proposed' })}>
            Show proposed rules
          </Button>
        </div>
      )}
      <RuleTabs rules={rules} filter={filter} onFilter={setFilter} onEdit={onEdit} />
      <RuleEditor editing={editing} onClose={() => setEditing(null)} />
    </>
  )
}
