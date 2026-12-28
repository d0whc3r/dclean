import type { RuleView } from '@dclean/api'
import { Badge } from '@dclean/ui/components/badge'
import { Card } from '@dclean/ui/components/card'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@dclean/ui/components/tabs'
import { useState } from 'react'

import { formatCount } from '@/lib/format'

import { filterRules, NO_FILTER, type RuleFilter } from './filters'
import type { OnEdit } from './RuleActions'
import { RuleFilters } from './RuleFilters'
import { RuleTable, type Selection } from './RuleTable'

type Group = 'found' | 'other'

function TabLabel({ label, count }: { label: string; count: number }) {
  return (
    <>
      {label}
      <Badge variant="secondary" className="measured">
        {formatCount(count)}
      </Badge>
    </>
  )
}

/**
 * The rules in one card: a tab of the rules that found something on this machine, a tab of the
 * other rules, each with the filters. It opens on the found rules when there are any.
 */
export function RuleTabs({
  rules,
  keepKey,
  filter,
  onFilter,
  onEdit,
  selection,
  onSelection,
  onDetails,
}: Selection & {
  rules: RuleView[]
  /** Keeps the rows in place until it changes; see `useDataTable`. */
  keepKey: string | null
  filter: RuleFilter
  onFilter: (filter: RuleFilter) => void
  onEdit: OnEdit
}) {
  const anyFound = rules.some((rule) => rule.found_count > 0)
  const [group, setGroup] = useState<Group>(anyFound ? 'found' : 'other')
  const shown = filterRules(rules, filter)
  const found = shown.filter((rule) => rule.found_count > 0)
  const other = shown.filter((rule) => rule.found_count === 0)
  const filters = {
    filters: <RuleFilters rules={rules} filter={filter} onChange={onFilter} />,
    filtersActive: Object.values(filter).some((value) => value !== ''),
    onClearFilters: () => onFilter(NO_FILTER),
    keepKey: keepKey === null ? null : JSON.stringify([keepKey, filter]),
    goneNote: (rule: RuleView) =>
      rules.some(({ id }) => id === rule.id) ? 'No longer in this list' : 'Removed',
  }

  return (
    <Card className="gap-0 p-0">
      <Tabs value={group} onValueChange={(value: Group) => setGroup(value)}>
        <div className="flex flex-wrap items-center gap-3 border-b px-4 py-2">
          <TabsList variant="line" aria-label="Rules" activateOnFocus>
            <TabsTrigger value="found">
              <TabLabel label="Found on this machine" count={found.length} />
            </TabsTrigger>
            <TabsTrigger value="other">
              <TabLabel label="Other rules" count={other.length} />
            </TabsTrigger>
          </TabsList>
        </div>
        <TabsContent value="found" className="p-4">
          {anyFound ? (
            <RuleTable
              rules={found}
              {...{ onEdit, selection, onSelection, onDetails, ...filters }}
            />
          ) : (
            <p className="m-0 text-muted-foreground">
              No rule found anything yet. Scan a folder, or open Tool caches to measure the caches.
            </p>
          )}
        </TabsContent>
        <TabsContent value="other" className="p-4">
          <RuleTable rules={other} {...{ onEdit, selection, onSelection, onDetails, ...filters }} />
        </TabsContent>
      </Tabs>
    </Card>
  )
}
