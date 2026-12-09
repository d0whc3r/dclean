import { gridTracks, visibleColumns } from '@/components/data-table/columns'
import { useWidth } from '@/components/data-table/useDataTable'
import { useWidthStep } from '@/lib/width-step'

/** The columns of the Explorer list, which hide by the rule of every table (`visibleColumns`). */
const EXPLORER_COLUMNS = [
  { id: 'select', size: 36 },
  { id: 'name', size: 176, grow: true },
  { id: 'size', size: 88 },
  { id: 'share', size: 64, priority: 2 },
  { id: 'cleanable', size: 88 },
  { id: 'findings', size: 112, priority: 1 },
  { id: 'actions', size: 36 },
]

/** The hidden columns and the grid tracks of the Explorer list, for the width of its scroll box. */
export function useExplorerColumns() {
  const { width, scrollRef, scrollElement } = useWidth()
  const hidden: Partial<Record<string, boolean>> = visibleColumns(
    EXPLORER_COLUMNS,
    width,
    useWidthStep(),
  )
  const tracks = gridTracks(EXPLORER_COLUMNS.filter((column) => hidden[column.id] !== false))
  return { hidden, tracks, scrollRef, scrollElement }
}
