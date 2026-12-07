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

/** Compact label for a mount point: `/` stays `/`, `/Volumes/Data` becomes `Data`. */
export function volumeLabel(mount: string): string {
  if (mount === '/' || mount === '') {
    return '/'
  }
  const parts = mount.split('/').filter(Boolean)
  return parts.at(-1) ?? mount
}
