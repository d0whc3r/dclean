import type { Candidate } from '@dclean/api'
import { Button, buttonVariants } from '@dclean/ui/components/button'
import {
  Popover,
  PopoverContent,
  PopoverTitle,
  PopoverTrigger,
} from '@dclean/ui/components/popover'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@dclean/ui/components/select'
import {
  CheckSquare,
  ChevronsDownUp,
  ChevronsUpDown,
  Layers,
  PanelRightClose,
  PanelRightOpen,
} from 'lucide-react'

import { ColumnsMenu } from '@/components/data-table/ColumnsMenu'
import type { DataTableModel } from '@/components/data-table/useDataTable'
import { formatCount } from '@/lib/format'

import { GROUP_OPTIONS, type GroupBy, type SelectionPreset } from './grouping'

export interface CleanupToolbarActionsProps {
  model: DataTableModel<Candidate>
  groupBy: GroupBy
  onGroupByChange: (next: GroupBy) => void
  onExpandAll: () => void
  onCollapseAll: () => void
  hasGroups: boolean
  allCollapsed: boolean
  staleCount: number
  onPreset: (preset: SelectionPreset) => void
  inspectorOpen: boolean
  onToggleInspector: () => void
}

function SelectionPresetsMenu({
  staleCount,
  onPreset,
}: {
  staleCount: number
  onPreset: (preset: SelectionPreset) => void
}) {
  return (
    <Popover>
      <PopoverTrigger className={buttonVariants({ variant: 'outline', size: 'sm' })}>
        <CheckSquare aria-hidden="true" />
        Select
      </PopoverTrigger>
      <PopoverContent className="grid w-56 gap-1.5">
        <PopoverTitle>Quick selection</PopoverTitle>
        <Button
          variant="ghost"
          size="sm"
          className="justify-start"
          onClick={() => onPreset('safe')}
        >
          Select all Safe
        </Button>
        <Button
          variant="ghost"
          size="sm"
          className="justify-start"
          disabled={staleCount === 0}
          onClick={() => onPreset('stale')}
        >
          Select stale (&gt;30 days)
          {staleCount > 0 && (
            <span className="ms-auto text-xs text-muted-foreground">{formatCount(staleCount)}</span>
          )}
        </Button>
        <Button
          variant="ghost"
          size="sm"
          className="justify-start"
          onClick={() => onPreset('visible')}
        >
          Select visible
        </Button>
        <Button
          variant="ghost"
          size="sm"
          className="justify-start"
          onClick={() => onPreset('invert')}
        >
          Invert selection
        </Button>
        <Button
          variant="ghost"
          size="sm"
          className="justify-start"
          onClick={() => onPreset('clear')}
        >
          Clear selection
        </Button>
      </PopoverContent>
    </Popover>
  )
}

/** Grouping selector, expand/collapse toggle, quick selection presets, columns menu, and inspector toggle. */
export function CleanupToolbarActions({
  model,
  groupBy,
  onGroupByChange,
  onExpandAll,
  onCollapseAll,
  hasGroups,
  allCollapsed,
  staleCount,
  onPreset,
  inspectorOpen,
  onToggleInspector,
}: CleanupToolbarActionsProps) {
  'use no memo'
  return (
    <>
      <Select
        items={GROUP_OPTIONS.map((option) => ({ value: option.value, label: option.label }))}
        value={groupBy}
        onValueChange={(value) => {
          if (value !== null) {
            onGroupByChange(value)
          }
        }}
      >
        <SelectTrigger aria-label="Group by">
          <Layers aria-hidden="true" className="size-3.5 text-muted-foreground" />
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {GROUP_OPTIONS.map((option) => (
            <SelectItem key={option.value} value={option.value}>
              {option.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      {groupBy !== 'flat' && hasGroups && (
        <Button
          variant="outline"
          size="sm"
          onClick={allCollapsed ? onExpandAll : onCollapseAll}
          aria-label={allCollapsed ? 'Expand all groups' : 'Collapse all groups'}
        >
          {allCollapsed ? (
            <>
              <ChevronsUpDown aria-hidden="true" />
              Expand all
            </>
          ) : (
            <>
              <ChevronsDownUp aria-hidden="true" />
              Collapse all
            </>
          )}
        </Button>
      )}
      <div className="ms-auto flex flex-wrap items-center gap-2">
        <SelectionPresetsMenu staleCount={staleCount} onPreset={onPreset} />
        {groupBy === 'flat' && <ColumnsMenu model={model} />}
        <Button
          variant="outline"
          size="sm"
          onClick={onToggleInspector}
          aria-pressed={inspectorOpen}
          aria-label={inspectorOpen ? 'Hide inspector' : 'Show inspector'}
        >
          {inspectorOpen ? (
            <PanelRightClose aria-hidden="true" />
          ) : (
            <PanelRightOpen aria-hidden="true" />
          )}
          <span className="max-sm:sr-only">Inspector</span>
        </Button>
      </div>
    </>
  )
}
