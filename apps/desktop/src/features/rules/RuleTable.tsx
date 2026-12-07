import type { RuleView } from '@dclean/api'
import { Switch } from '@dclean/ui/components/switch'
import { SafetyBadge } from '@dclean/ui/patterns/safety'

import { RuleCell } from '@/components/data'
import type { DataColumn } from '@/components/data-table/columns'
import { DataTable } from '@/components/data-table/DataTable'
import { formatBytes, formatCount } from '@/lib/format'

import { useSetRuleEnabled } from './rule-actions'

function Matches({ rule }: { rule: RuleView }) {
  if (rule.kind === 'cache') {
    return (
      <span className="font-mono text-[0.9em] wrap-anywhere text-foreground/80">
        {rule.paths.join(', ')}
      </span>
    )
  }
  return (
    <span className="font-mono text-[0.9em] wrap-anywhere text-foreground/80">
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

function ruleColumns(onEnabled: (id: string, enabled: boolean) => void): DataColumn<RuleView>[] {
  return [
    {
      id: 'enabled',
      header: <span className="sr-only">Enabled</span>,
      width: '3rem',
      minWidth: 48,
      cell: (rule) => (
        <Switch
          checked={rule.enabled}
          onCheckedChange={(enabled) => onEnabled(rule.id, enabled)}
          aria-label={`Use the rule ${rule.name}`}
        />
      ),
    },
    {
      id: 'rule',
      header: 'Rule',
      width: 'minmax(10rem,1fr)',
      minWidth: 160,
      cell: (rule) => <RuleCell ecosystem={rule.ecosystem}>{rule.name}</RuleCell>,
    },
    {
      id: 'matches',
      header: 'Matches',
      width: 'minmax(10rem,1.5fr)',
      minWidth: 160,
      priority: 1,
      cell: (rule) => <Matches rule={rule} />,
    },
    {
      id: 'safety',
      header: 'Safety',
      width: '7rem',
      minWidth: 112,
      priority: 2,
      cell: (rule) => <SafetyBadge safety={rule.safety} />,
    },
    {
      id: 'clean',
      header: 'Clean with',
      width: 'minmax(7rem,1fr)',
      minWidth: 112,
      priority: 3,
      cell: (rule) =>
        rule.clean_cmd === null ? (
          <span className="text-muted-foreground">Trash</span>
        ) : (
          <span className="measured wrap-anywhere">{rule.clean_cmd}</span>
        ),
    },
    {
      id: 'found',
      header: 'Found now',
      width: '10rem',
      minWidth: 160,
      className: 'flex justify-end measured',
      sortValue: (rule) => rule.found_bytes,
      cell: (rule) => (
        <span className="text-right">
          <Found rule={rule} />
        </span>
      ),
    },
  ]
}

/** The table of rules, with a switch that turns each rule on or off. */
export function RuleTable({ rules }: { rules: RuleView[] }) {
  const setEnabled = useSetRuleEnabled()
  return (
    <DataTable
      label="Rules"
      rows={rules}
      columns={ruleColumns((id, enabled) => setEnabled.mutate({ id, enabled }))}
      getRowId={(rule) => rule.id}
      rowHeight={44}
    />
  )
}
