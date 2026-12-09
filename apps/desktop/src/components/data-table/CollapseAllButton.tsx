import { Button } from '@dclean/ui/components/button'
import { ChevronsDownUp, ChevronsUpDown } from 'lucide-react'

/** The button that collapses every group of a grouped table, or expands them all when all are collapsed. */
export function CollapseAllButton({
  allCollapsed,
  onExpandAll,
  onCollapseAll,
}: {
  allCollapsed: boolean
  onExpandAll: () => void
  onCollapseAll: () => void
}) {
  return (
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
  )
}
