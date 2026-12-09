import type { UnreadableReason } from '@dclean/api'

const UNITS = ['B', 'KiB', 'MiB', 'GiB', 'TiB', 'PiB'] as const
const STEP = 1024

/** A size in binary units, split into the number and the unit, for example 76.1 and GiB. */
export function sizeParts(bytes: number): { value: string; unit: string } {
  let value = bytes
  let index = 0
  while (value >= STEP && index < UNITS.length - 1) {
    value /= STEP
    index += 1
  }
  return { value: index === 0 ? String(value) : value.toFixed(1), unit: UNITS[index] }
}

export function formatBytes(bytes: number): string {
  const { value, unit } = sizeParts(bytes)
  return `${value} ${unit}`
}

export function formatCount(count: number): string {
  return count.toLocaleString('en-US')
}

export function percent(part: number, whole: number): string {
  return whole > 0 ? `${Math.round((part / whole) * 100)}%` : '0%'
}

/** The folder part and the last name of a path. */
export function splitPath(path: string): { dir: string; name: string } {
  const index = path.lastIndexOf('/')
  return { dir: path.slice(0, index + 1), name: path.slice(index + 1) }
}

/**
 * A path in two parts for a shortening in the middle: the `head`, which gives way first, and the
 * `tail`, the last `keep` names, which stays in view.
 */
export function middlePath(path: string, keep = 2): { head: string; tail: string } {
  const parts = path.split('/')
  const cut = Math.max(parts.length - keep, 0)
  return {
    head: cut > 0 ? `${parts.slice(0, cut).join('/')}/` : '',
    tail: parts.slice(cut).join('/'),
  }
}

export function sumSizes(items: readonly { size: number }[]): number {
  return items.reduce((total, item) => total + item.size, 0)
}

/** The bytes that a cleanup of `items` can free: a match that its rule only reports counts 0. */
export function sumCleanable(items: readonly { size: number; report_only: boolean }[]): number {
  return sumSizes(items.filter((item) => !item.report_only))
}

/** Why an entry cannot be read, as `UnreadableReason::text` says it in Rust. */
export const UNREADABLE_REASON: Record<UnreadableReason, string> = {
  denied: 'Permission denied',
  missing: 'Gone during the scan',
  error: 'Read error',
}
