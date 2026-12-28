import type { RuleView } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { useCallback, useState, type ComponentProps } from 'react'

import { blankDraft, draftFromRule, type EditorMode } from './draft'
import { ExportRules } from './ExportRules'
import { NO_FILTER, type RuleFilter } from './filters'
import { ImportRules } from './ImportRules'
import { RuleDetails } from './RuleDetails'
import { RuleEditor, type Editing } from './RuleEditor'
import { RuleTabs } from './RuleTabs'

/**
 * The rules table with its filters and selection, New rule, Import TOML, Export selected, the
 * proposals banner, the details of a rule, and the editor.
 */
export function RuleWorkspace({
  rules,
  keepKey,
}: {
  rules: RuleView[]
  /** Keeps the rows in place until it changes; see `useDataTable`. */
  keepKey: string | null
}) {
  const [filter, setFilter] = useState<RuleFilter>(NO_FILTER)
  const [editing, setEditing] = useState<Editing | null>(null)
  const [selection, setSelection] = useState<ComponentProps<typeof RuleTabs>['selection']>({})
  const [details, setDetails] = useState<string | null>(null)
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
        <ExportRules rules={rules.filter((rule) => selection[rule.id])} />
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
      <RuleTabs
        rules={rules}
        keepKey={keepKey}
        filter={filter}
        onFilter={setFilter}
        onEdit={onEdit}
        selection={selection}
        onSelection={setSelection}
        onDetails={setDetails}
      />
      <RuleDetails id={details} onClose={() => setDetails(null)} />
      <RuleEditor editing={editing} onClose={() => setEditing(null)} />
    </>
  )
}
