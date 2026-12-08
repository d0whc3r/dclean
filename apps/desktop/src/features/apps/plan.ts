import type { Confidence, PartialReason, PlanItem, UnreadableReason } from '@dclean/api'
import type { RowSelectionState } from '@tanstack/react-table'

import { UNREADABLE_REASON } from '@/lib/format'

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

/** Why an entry cannot be read, in lower case inside a sentence. */
export function reasonText(reason: UnreadableReason): string {
  return UNREADABLE_REASON[reason].toLowerCase()
}

/** The step that lets dclean read a folder, when there is one. */
export function partialNextStep(reason: UnreadableReason): string | null {
  return reason === 'denied'
    ? 'On macOS, give dclean Full Disk Access in System Settings, Privacy & Security.'
    : null
}

/** Why a size is incomplete, as `PartialReason` shows it in Rust, with the next step. */
export function partialSentence(partial: PartialReason): string {
  const more = partial.more > 0 ? ` and ${partial.more} more` : ''
  const next = partialNextStep(partial.reason)
  const sentence = `dclean cannot read ${partial.path} (${reasonText(partial.reason)})${more}.`
  return next === null ? sentence : `${sentence} ${next}`
}

export const CONFIDENCE: Record<Confidence, { label: string; rank: number }> = {
  high: { label: 'High', rank: 0 },
  medium: { label: 'Medium', rank: 1 },
  low: { label: 'Low', rank: 2 },
}
