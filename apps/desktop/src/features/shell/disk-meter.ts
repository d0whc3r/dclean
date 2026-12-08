import type { DiskUsage } from '@dclean/api'

export const DISK_WARNING_PCT = 85
export const DISK_CRITICAL_PCT = 95

export type DiskTone = 'normal' | 'warning' | 'critical'

/** Percentage of the volume currently used, clamped to 0–100. */
export function usedPercent(disk: DiskUsage): number {
  if (disk.total_bytes <= 0) {
    return 0
  }
  return Math.min(100, Math.round((disk.used_bytes / disk.total_bytes) * 100))
}

/** Calm semantic threshold for the disk meter: normal, warning >= 85%, critical >= 95%. */
export function diskTone(usedPct: number): DiskTone {
  if (usedPct >= DISK_CRITICAL_PCT) {
    return 'critical'
  }
  if (usedPct >= DISK_WARNING_PCT) {
    return 'warning'
  }
  return 'normal'
}

/** Why free space may not grow after a cleanup, or `null` when the volume has no local snapshots. */
export function snapshotNote(disk: DiskUsage): string | null {
  const count = disk.local_snapshots
  if (count === null) {
    return 'Snapshot analysis is unavailable on this filesystem.'
  }
  if (count === 0) {
    return null
  }
  return count === 1
    ? 'Free space may not grow after a cleanup because 1 local snapshot keeps the blocks.'
    : `Free space may not grow after a cleanup because ${count} local snapshots keep the blocks.`
}

/** Compact label for a mount point: `/` stays `/`, `/Volumes/Data` becomes `Data`. */
export function volumeLabel(mount: string): string {
  if (mount === '/' || mount === '') {
    return '/'
  }
  const parts = mount.split('/').filter(Boolean)
  return parts.at(-1) ?? mount
}
