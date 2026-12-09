import type { Candidate } from '@dclean/api'
import { Button, buttonVariants } from '@dclean/ui/components/button'
import {
  Popover,
  PopoverContent,
  PopoverTitle,
  PopoverTrigger,
} from '@dclean/ui/components/popover'
import {
  CheckSquare,
  ChevronsDownUp,
  ChevronsUpDown,
  PanelRightClose,
  PanelRightOpen,
} from 'lucide-react'

import { ColumnsMenu } from '@/components/data-table/ColumnsMenu'
import type { DataTableModel } from '@/components/data-table/useDataTable'
import { Choice } from '@/components/filters/FilterSelect'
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
      <Choice label="Group by" value={groupBy} options={GROUP_OPTIONS} onChange={onGroupByChange} />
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
          className="compact:hidden"
          aria-pressed={inspectorOpen}
          aria-label={inspectorOpen ? 'Hide inspector' : 'Show inspector'}
        >
          {inspectorOpen ? (
            <PanelRightClose aria-hidden="true" />
          ) : (
            <PanelRightOpen aria-hidden="true" />
          )}
          <span className="narrow:sr-only">Inspector</span>
        </Button>
      </div>
    </>
  )
}
