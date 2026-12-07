export interface Rect {
  x: number
  y: number
  w: number
  h: number
}

interface Weighted<T> {
  item: T
  area: number
}

/** How many of the next items go in one row: the count that keeps the tiles closest to squares. */
function rowLength<T>(rest: readonly Weighted<T>[], short: number): number {
  let best = Number.POSITIVE_INFINITY
  let sum = 0
  let min = Number.POSITIVE_INFINITY
  let max = 0
  for (const [index, entry] of rest.entries()) {
    sum += entry.area
    min = Math.min(min, entry.area)
    max = Math.max(max, entry.area)
    const worst = Math.max((short * short * max) / (sum * sum), (sum * sum) / (short * short * min))
    if (worst > best) {
      return index
    }
    best = worst
  }
  return rest.length
}

/**
 * The squarified treemap layout (Bruls, Huizing, van Wijk). The items must come largest first.
 * Items with no size get no tile.
 */
export function squarify<T>(
  items: readonly T[],
  sizeOf: (item: T) => number,
  box: Rect,
): (Rect & { item: T })[] {
  const total = items.reduce((sum, item) => sum + sizeOf(item), 0)
  if (total <= 0 || box.w <= 0 || box.h <= 0) {
    return []
  }
  const scale = (box.w * box.h) / total
  let rest = items.map((item) => ({ item, area: sizeOf(item) * scale })).filter((e) => e.area > 0)
  let free = { ...box }
  const tiles: (Rect & { item: T })[] = []
  while (rest.length > 0) {
    const wide = free.w >= free.h
    const short = Math.min(free.w, free.h)
    const row = rest.slice(0, rowLength(rest, short))
    const thick = row.reduce((sum, entry) => sum + entry.area, 0) / short
    let offset = 0
    for (const { item, area } of row) {
      const length = area / thick
      tiles.push(
        wide
          ? { item, x: free.x, y: free.y + offset, w: thick, h: length }
          : { item, x: free.x + offset, y: free.y, w: length, h: thick },
      )
      offset += length
    }
    free = wide
      ? { x: free.x + thick, y: free.y, w: free.w - thick, h: free.h }
      : { x: free.x, y: free.y + thick, w: free.w, h: free.h - thick }
    rest = rest.slice(row.length)
  }
  return tiles
}
