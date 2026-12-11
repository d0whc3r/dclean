import type { TreeEntry } from '@dclean/api'

import { squarify, type Rect } from './squarify'

/** One tile of the treemap: an entry, its box, and its level (1 for a child of the folder). */
export interface Tile extends Rect {
  entry: TreeEntry
  level: number
  /** Whether the tile shows a level inside it. */
  nested: boolean
  /** The entry that gives the color: the folder above when all of that folder can be cleaned. */
  paint: TreeEntry
}

/** ponytail: 300 tiles for all levels together; smaller ones are too thin to see or click. */
export const MAX_TILES = 300
/** A folder tile smaller than this shows no level inside it. */
const NEST_MIN_W = 60
const NEST_MIN_H = 48
/** The band at the top of a folder tile with levels inside, for its name. */
export const HEAD_H = 18
const PAD = 3

type Weight = (entry: TreeEntry) => number

interface Level {
  entries: readonly TreeEntry[]
  box: Rect
  level: number
  /** The folder tile that holds the level. */
  parent?: Tile
}

/** Whether `tile` is big enough, and deep enough, to show a level inside it. */
function opens(tile: Tile, depth: number): boolean {
  return tile.level < depth && tile.entry.is_dir && tile.w >= NEST_MIN_W && tile.h >= NEST_MIN_H
}

/** The box inside `tile`, below its name band. */
function inside(tile: Tile): Rect {
  return { x: tile.x + PAD, y: tile.y + HEAD_H, w: tile.w - 2 * PAD, h: tile.h - HEAD_H - PAD }
}

/** The children of a folder that can all be cleaned take its color. */
function paintOf(entry: TreeEntry, parent: Tile | undefined): TreeEntry {
  const above = parent?.paint
  return above !== undefined && above.size > 0 && above.cleanable_bytes >= above.size
    ? above
    : entry
}

/** The entries largest first by `weight`, as the layout needs them. */
function largest(list: readonly TreeEntry[], weight: Weight): TreeEntry[] {
  return list.toSorted((a, b) => weight(b) - weight(a))
}

/** The tiles of one level in its box, with the area of each tile by `weight`. */
function place({ entries, box, level, parent }: Level, weight: Weight): Tile[] {
  const placed: Tile[] = []
  for (const { item, ...rect } of squarify(entries, weight, box)) {
    placed.push({ entry: item, level, nested: false, paint: paintOf(item, parent), ...rect })
  }
  return placed
}

/**
 * The tiles of `depth` levels below a folder, largest first in each level. A level gets its tiles
 * before the next level, and a folder opens only while the budget has room: a folder that loads
 * holds one tile of it, and a loaded one holds its children. `childrenOf` gives the children of a
 * node, or undefined while they load. `looked` is each node whose children the layout asked for.
 * `weight` gives the area of a tile in `box`: the size by default.
 */
export function nestedTiles(
  entries: readonly TreeEntry[],
  childrenOf: (node: number) => readonly TreeEntry[] | undefined,
  depth: number,
  { box, weight = (entry) => entry.size }: { box: Rect; weight?: Weight },
): { tiles: Tile[]; looked: number[] } {
  const tiles: Tile[] = []
  const looked: number[] = []
  const queue: Level[] = [{ entries: largest(entries, weight).slice(0, MAX_TILES), box, level: 1 }]
  // The tiles placed, and the tiles that the levels in the queue hold.
  let planned = queue[0]?.entries.length ?? 0
  for (let next = queue.shift(); next !== undefined; next = queue.shift()) {
    const { level, parent } = next
    const placed = place(next, weight)
    tiles.push(...placed)
    if (parent !== undefined) {
      parent.nested = placed.length > 0
    }
    for (const tile of placed.filter((t) => opens(t, depth))) {
      if (planned >= MAX_TILES) {
        break
      }
      looked.push(tile.entry.node)
      const children = childrenOf(tile.entry.node)
      const take = children === undefined ? 1 : Math.min(children.length, MAX_TILES - planned)
      planned += take
      if (children !== undefined && take > 0) {
        queue.push({
          entries: largest(children, weight).slice(0, take),
          box: inside(tile),
          level: level + 1,
          parent: tile,
        })
      }
    }
  }
  return { tiles, looked }
}

export type Direction = 'ArrowLeft' | 'ArrowRight' | 'ArrowUp' | 'ArrowDown'

export function isDirection(key: string): key is Direction {
  return key === 'ArrowLeft' || key === 'ArrowRight' || key === 'ArrowUp' || key === 'ArrowDown'
}

/**
 * The tile of the same level nearest to `from` in `direction`, or undefined at the edge. The
 * distance across the direction counts double, so the move stays in a row or a column.
 */
export function nextTile(tiles: readonly Tile[], from: Tile, direction: Direction) {
  const cx = from.x + from.w / 2
  const cy = from.y + from.h / 2
  let best: Tile | undefined
  let bestScore = Number.POSITIVE_INFINITY
  for (const tile of tiles) {
    if (tile === from || tile.level !== from.level) {
      continue
    }
    const dx = tile.x + tile.w / 2 - cx
    const dy = tile.y + tile.h / 2 - cy
    const [along, across] = {
      ArrowRight: [dx, dy],
      ArrowLeft: [-dx, dy],
      ArrowDown: [dy, dx],
      ArrowUp: [-dy, dx],
    }[direction]
    const score = along + 2 * Math.abs(across)
    if (along > 0 && score < bestScore) {
      best = tile
      bestScore = score
    }
  }
  return best
}
