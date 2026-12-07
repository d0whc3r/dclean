import type { Confidence, PlanItem } from '@dclean/api'
import type { RowSelectionState } from '@tanstack/react-table'

/** dclean runs no root action yet, so an item that needs root cannot be selected. */
export function canSelect(item: PlanItem): boolean {
  return !item.needs_root
}

/** The selection when a plan opens: the high-confidence items that dclean can move. */
export function defaultSelection(items: readonly PlanItem[]): RowSelectionState {
  return Object.fromEntries(
    items
      .filter((item) => item.confidence === 'high' && canSelect(item))
      .map((item) => [item.path, true]),
  )
}

export const CONFIDENCE: Record<Confidence, { label: string; rank: number }> = {
  high: { label: 'High', rank: 0 },
  medium: { label: 'Medium', rank: 1 },
  low: { label: 'Low', rank: 2 },
}
