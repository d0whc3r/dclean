import type { RuleView } from '@dclean/api'
import { Badge } from '@dclean/ui/components/badge'
import { Card } from '@dclean/ui/components/card'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@dclean/ui/components/tabs'
import { Segmented } from '@dclean/ui/patterns/segmented'
import { useState } from 'react'

import { formatCount } from '@/lib/format'

import { RuleTable } from './RuleTable'

type Kind = 'all' | RuleView['kind']
type Group = 'found' | 'other'

const KINDS = [
  { value: 'all', label: 'All' },
  { value: 'project', label: 'Project' },
  { value: 'cache', label: 'Tool cache' },
] as const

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
 * other rules, and a filter of the rule kind. It opens on the found rules when there are any.
 */
export function RuleTabs({ rules }: { rules: RuleView[] }) {
  const [kind, setKind] = useState<Kind>('all')
  const [group, setGroup] = useState<Group>(() =>
    rules.some((rule) => rule.found_count > 0) ? 'found' : 'other',
  )
  const shown = rules.filter((rule) => kind === 'all' || rule.kind === kind)
  const found = shown.filter((rule) => rule.found_count > 0)
  const other = shown.filter((rule) => rule.found_count === 0)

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
          <Segmented
            label="Rule kind"
            value={kind}
            options={KINDS}
            onValueChange={setKind}
            className="ms-auto"
          />
        </div>
        <TabsContent value="found" className="p-4">
          {found.length > 0 ? (
            <RuleTable rules={found} />
          ) : (
            <p className="m-0 text-muted-foreground">
              No rule found anything yet. Scan a folder, or open Tool caches to measure the caches.
            </p>
          )}
        </TabsContent>
        <TabsContent value="other" className="p-4">
          <RuleTable rules={other} />
        </TabsContent>
      </Tabs>
    </Card>
  )
}
