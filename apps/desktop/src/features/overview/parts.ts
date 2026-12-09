import type { Candidate, DiskUsage, Safety } from '@dclean/api'

import { SAFETY_COLOR } from '@/lib/ecosystems'
import { sumCleanable } from '@/lib/format'

/** The id of the Empty Trash button, the target of the Trash part. */
export const EMPTY_TRASH_ID = 'empty-trash'

/** Where a click on a part goes: a filtered section, or the Empty Trash button. */
export type PartTarget = Safety | 'artifacts' | 'caches' | 'trash'

export interface StackPart {
  label: string
  note?: string
  bytes: number
  color: string
  target?: PartTarget
}

/** The parts of the safety bar: the size of the items of each safety level. */
export function bySafety(items: Candidate[]): StackPart[] {
  const notes = {
    safe: 'comes back by itself',
    caution: 'large download or local state',
    dangerous: 'can lose data',
  }
  const labels = { safe: 'Safe', caution: 'Caution', dangerous: 'Dangerous' }
  return (['safe', 'caution', 'dangerous'] as const).map((safety) => ({
    label: labels[safety],
    note: notes[safety],
    bytes: sumCleanable(items.filter((item) => item.safety === safety)),
    color: SAFETY_COLOR[safety],
    target: safety,
  }))
}

/** The parts of the disk bar. The artifacts, caches, and Trash count as part of the used space. */
export function diskParts(
  disk: DiskUsage,
  artifactBytes: number,
  cacheBytes: number,
  trashBytes: number,
): StackPart[] {
  return [
    {
      label: 'Build artifacts',
      bytes: artifactBytes,
      color: 'var(--color-primary)',
      target: 'artifacts',
    },
    { label: 'Tool caches', bytes: cacheBytes, color: 'var(--color-info)', target: 'caches' },
    { label: 'Trash', bytes: trashBytes, color: 'var(--color-mark-trash)', target: 'trash' },
    {
      label: 'Other used',
      bytes: Math.max(0, disk.used_bytes - artifactBytes - cacheBytes - trashBytes),
      color: 'var(--color-mark-other)',
    },
    { label: 'Free', bytes: disk.free_bytes, color: 'var(--color-mark-free)' },
  ]
}
