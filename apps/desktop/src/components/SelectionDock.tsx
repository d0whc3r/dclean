import { Button } from '@dclean/ui/components/button'
import type { ReactNode } from 'react'

/**
 * The bar under a list while rows are selected: what the selection holds, a Clear button, and the
 * actions for all of its rows. It sticks to the bottom of the window while the list scrolls.
 */
export function SelectionDock({
  status,
  onClear,
  children,
}: {
  /** The count and the size of the selection, and any warning about it. */
  status: ReactNode
  onClear: () => void
  /** The actions, the main one last. */
  children: ReactNode
}) {
  // It sticks as far from the window edge as the padding of `main`, so it sits at the same place
  // whether the page scrolls or not.
  return (
    <div className="sticky bottom-6 z-30 flex flex-wrap items-center justify-between gap-3 rounded-xl border border-input bg-muted py-3 ps-4 pe-3 narrow:bottom-4">
      <div className="flex flex-wrap items-center gap-3">{status}</div>
      <div className="flex flex-wrap items-center gap-2">
        <Button variant="ghost" size="sm" onClick={onClear}>
          Clear
        </Button>
        {children}
      </div>
    </div>
  )
}
