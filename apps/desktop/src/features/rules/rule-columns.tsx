import type { RuleView } from '@dclean/api'
import { Checkbox } from '@dclean/ui/components/checkbox'
import { Switch } from '@dclean/ui/components/switch'
import { SafetyBadge } from '@dclean/ui/patterns/safety'

import { RuleCell } from '@/components/data'
import type { DataColumn } from '@/components/data-table/features'
import { sortBySafety } from '@/lib/safety'

import { RuleActions, type OnEdit } from './RuleActions'
import { Found, Matches, OriginBadge, RuleHint } from './RuleCells'

const ORIGIN_COLUMN: DataColumn<RuleView> = {
  id: 'origin',
  header: 'Origin',
  meta: { label: 'Origin', priority: 2 },
  size: 104,
  enableResizing: false,
  accessorFn: (rule) => rule.origin,
  sortFn: 'text',
  cell: ({ row }) => <OriginBadge rule={row.original} />,
}

const SELECT_COLUMN: DataColumn<RuleView> = {
  id: 'select',
  meta: { label: 'Select' },
  size: 40,
  enableResizing: false,
  enableHiding: false,
  enableSorting: false,
  header: ({ table }) => (
    <Checkbox
      aria-label="Select all shown rules"
      // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
      checked={table.getIsAllPageRowsSelected()}
      indeterminate={table.getIsSomePageRowsSelected() && !table.getIsAllPageRowsSelected()}
      onCheckedChange={(on) => table.toggleAllPageRowsSelected(on)}
    />
  ),
  cell: ({ row }) => (
    <Checkbox
      aria-label={`Select the rule ${row.original.name}`}
      // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
      checked={row.getIsSelected()}
      onCheckedChange={(checked) => row.toggleSelected(checked)}
    />
  ),
}

function actionsColumn(onEdit: OnEdit, onRemove: (rule: RuleView) => void): DataColumn<RuleView> {
  return {
    id: 'actions',
    header: () => <span className="sr-only">Actions</span>,
    meta: { label: 'Actions' },
    size: 48,
    enableResizing: false,
    enableHiding: false,
    enableSorting: false,
    cell: ({ row }) => <RuleActions rule={row.original} onEdit={onEdit} onRemove={onRemove} />,
  }
}

function enabledColumn(onEnabled: (id: string, enabled: boolean) => void): DataColumn<RuleView> {
  return {
    id: 'enabled',
    header: () => <span className="sr-only">Enabled</span>,
    meta: { label: 'Enabled' },
    size: 48,
    enableResizing: false,
    enableHiding: false,
    accessorFn: (rule) => Number(rule.enabled),
    sortFn: 'basic',
    cell: ({ row }) => (
      <Switch
        checked={row.original.enabled}
        onCheckedChange={(enabled) => onEnabled(row.original.id, enabled)}
        aria-label={`Use the rule ${row.original.name}`}
      />
    ),
  }
}

export function ruleColumns(
  onEnabled: (id: string, enabled: boolean) => void,
  onEdit: OnEdit,
  onDetails: (id: string) => void,
  onRemove: (rule: RuleView) => void,
): DataColumn<RuleView>[] {
  return [
    SELECT_COLUMN,
    enabledColumn(onEnabled),
    {
      id: 'rule',
      header: 'Rule',
      meta: { label: 'Rule' },
      size: 200,
      minSize: 120,
      maxSize: 400,
      accessorFn: (rule) => rule.name,
      sortFn: 'text',
      enableGlobalFilter: true,
      cell: ({ row }) => (
        <span className="flex min-w-0 items-center gap-1">
          <RuleCell ecosystem={row.original.ecosystem}>{row.original.name}</RuleCell>
          <RuleHint rule={row.original} onOpen={onDetails} />
        </span>
      ),
    },
    ORIGIN_COLUMN,
    {
      id: 'matches',
      header: 'Matches',
      meta: { label: 'Matches', priority: 1, grow: true },
      size: 160,
      enableResizing: false,
      enableSorting: false,
      accessorFn: (rule) => [...rule.paths, ...rule.dirs, ...rule.markers].join(' '),
      enableGlobalFilter: true,
      cell: ({ row }) => <Matches rule={row.original} />,
    },
    {
      id: 'safety',
      header: 'Safety',
      meta: { label: 'Safety', priority: 2 },
      size: 112,
      minSize: 96,
      maxSize: 200,
      accessorFn: (rule) => rule.safety,
      sortFn: sortBySafety,
      cell: ({ row }) => <SafetyBadge safety={row.original.safety} />,
    },
    {
      id: 'clean',
      header: 'Clean with',
      meta: { label: 'Clean with', priority: 3 },
      size: 160,
      minSize: 96,
      maxSize: 400,
      accessorFn: (rule) => rule.clean_cmd ?? '',
      sortFn: 'text',
      enableGlobalFilter: true,
      cell: ({ row }) =>
        row.original.clean_cmd === null ? (
          <span className="text-muted-foreground">Trash</span>
        ) : (
          <span className="measured wrap-anywhere">{row.original.clean_cmd}</span>
        ),
    },
    {
      id: 'found',
      header: 'Found now',
      meta: { label: 'Found now', className: 'flex justify-end measured' },
      // The widest value: the count, the size, and "report only".
      size: 224,
      minSize: 208,
      maxSize: 320,
      accessorFn: (rule) => rule.found_bytes,
      sortFn: 'basic',
      sortDescFirst: true,
      cell: ({ row }) => (
        <span className="min-w-0 truncate text-right">
          <Found rule={row.original} />
        </span>
      ),
    },
    actionsColumn(onEdit, onRemove),
  ]
}
