import type { Candidate, DiskUsage } from '@dclean/api'

import { SAFETY_COLOR } from '@/lib/ecosystems'
import { sumSizes } from '@/lib/format'

export interface StackPart {
  label: string
  note?: string
  bytes: number
  color: string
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
    bytes: sumSizes(items.filter((item) => item.safety === safety)),
    color: SAFETY_COLOR[safety],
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
    { label: 'Build artifacts', bytes: artifactBytes, color: 'var(--color-primary)' },
    { label: 'Tool caches', bytes: cacheBytes, color: 'var(--color-info)' },
    { label: 'Trash', bytes: trashBytes, color: 'var(--color-mark-trash)' },
    {
      label: 'Other used',
      bytes: Math.max(0, disk.used_bytes - artifactBytes - cacheBytes - trashBytes),
      color: 'var(--color-mark-other)',
    },
    { label: 'Free', bytes: disk.free_bytes, color: 'var(--color-mark-free)' },
  ]
}
