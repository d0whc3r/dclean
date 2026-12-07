import type { RuleView } from '@dclean/api'
import { Badge } from '@dclean/ui/components/badge'
import { Card } from '@dclean/ui/components/card'
import { Switch } from '@dclean/ui/components/switch'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@dclean/ui/components/table'
import { SafetyBadge } from '@dclean/ui/patterns/safety'
import type { ReactNode } from 'react'

import { RuleCell } from '@/components/data'
import { useSetRuleEnabled } from '@/lib/clean-actions'
import { formatBytes, formatCount } from '@/lib/format'

function Matches({ rule }: { rule: RuleView }) {
  if (rule.kind === 'cache') {
    return (
      <span className="font-mono text-[0.9em] text-foreground/80">{rule.paths.join(', ')}</span>
    )
  }
  return (
    <span className="font-mono text-[0.9em] text-foreground/80">
      {rule.dirs.join(', ')} <span className="font-sans text-muted-foreground">next to</span>{' '}
      {rule.markers.join(', ')}
    </span>
  )
}

function Found({ rule }: { rule: RuleView }) {
  if (rule.found_count === 0) {
    return <span className="text-muted-foreground">none</span>
  }
  return (
    <>
      {formatCount(rule.found_count)}{' '}
      <span className="text-muted-foreground">{rule.found_count === 1 ? 'dir,' : 'dirs,'}</span>{' '}
      {formatBytes(rule.found_bytes)}
    </>
  )
}

/** A titled group of rules, with the number of rules in it. */
export function RuleGroup(props: {
  id: string
  title: string
  count: number
  children: ReactNode
}) {
  return (
    <section aria-labelledby={props.id} className="grid gap-2">
      <h2 id={props.id} className="m-0 flex items-center gap-2 text-base font-medium">
        {props.title}
        <Badge variant="secondary" className="measured">
          {formatCount(props.count)}
        </Badge>
      </h2>
      {props.children}
    </section>
  )
}

/** The table of rules, with a switch that turns each rule on or off. */
export function RuleTable({ rules }: { rules: RuleView[] }) {
  const setEnabled = useSetRuleEnabled()

  return (
    <Card className="p-4">
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead className="w-8">
              <span className="sr-only">Enabled</span>
            </TableHead>
            <TableHead>Rule</TableHead>
            <TableHead>Matches</TableHead>
            <TableHead>Safety</TableHead>
            <TableHead>Clean with</TableHead>
            <TableHead className="text-right">Found now</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {rules.map((rule) => (
            <TableRow key={rule.id}>
              <TableCell>
                <Switch
                  checked={rule.enabled}
                  onCheckedChange={(enabled) => setEnabled.mutate({ id: rule.id, enabled })}
                  aria-label={`Use the rule ${rule.name}`}
                />
              </TableCell>
              <TableCell>
                <RuleCell ecosystem={rule.ecosystem}>{rule.name}</RuleCell>
              </TableCell>
              <TableCell className="whitespace-normal">
                <Matches rule={rule} />
              </TableCell>
              <TableCell>
                <SafetyBadge safety={rule.safety} />
              </TableCell>
              <TableCell>
                {rule.clean_cmd === null ? (
                  <span className="text-muted-foreground">Trash</span>
                ) : (
                  <span className="measured">{rule.clean_cmd}</span>
                )}
              </TableCell>
              <TableCell className="text-right measured">
                <Found rule={rule} />
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </Card>
  )
}
