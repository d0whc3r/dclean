import type { TreeEntry } from '@dclean/api'
import { describe, expect, it } from 'vitest'

import { MAX_TILES, nestedTiles, nextTile, type Tile } from './nested-treemap.ts'

const BOX = { x: 0, y: 0, w: 960, h: 600 }

function dir(node: number, size: number): TreeEntry {
  const extra = {
    descendants: 1,
    cleanable_bytes: 0,
    ecosystem: null,
    files: 1,
    newest_mtime: null,
  }
  return { node, name: `d${node}`, size, is_dir: true, ...extra }
}

/** A tile at a given place, 60 high on level 1 unless `h` says otherwise. */
function box(
  node: number,
  at: { x: number; y: number; w: number; h?: number; level?: number },
): Tile {
  const { level = 1, h = 60, ...rest } = at
  return { entry: dir(node, 1), level, nested: false, paint: dir(node, 1), h, ...rest }
}

describe('nestedTiles', () => {
  it('keeps all levels together within the tile budget, the first level first', () => {
    const top = Array.from({ length: 20 }, (_, index) => dir(index + 1, 1000))
    const children = Array.from({ length: 50 }, (_, index) => dir(1000 + index, 20))

    const { tiles, looked } = nestedTiles(top, () => children, 2, { box: BOX })

    expect(tiles).toHaveLength(MAX_TILES)
    expect(tiles.filter((tile) => tile.level === 1)).toHaveLength(20)
    // Five folders get their 50 children and the sixth the last 30; the others stay closed.
    expect(looked).toEqual([1, 2, 3, 4, 5, 6])
    expect(tiles.filter((tile) => tile.nested).map((tile) => tile.entry.node)).toEqual(looked)
  })

  it('opens no folder when the first level takes the whole budget', () => {
    const top = [dir(1, 1_000_000), ...Array.from({ length: 299 }, (_, index) => dir(index + 2, 1))]

    const { tiles, looked } = nestedTiles(top, () => [dir(9999, 1)], 2, { box: BOX })

    expect(looked).toEqual([])
    expect(tiles.some((tile) => tile.nested)).toBe(false)
  })

  it('paints the children of a folder that can all be cleaned with the color of that folder', () => {
    const artifact = { ...dir(1, 100), cleanable_bytes: 100 }
    const { tiles } = nestedTiles([artifact, dir(2, 100)], (node) => [dir(node * 10, 100)], 2, {
      box: BOX,
    })

    expect(tiles.find((tile) => tile.entry.node === 10)?.paint).toBe(artifact)
    expect(tiles.find((tile) => tile.entry.node === 20)?.paint.node).toBe(20)
  })

  it('moves right in the row, past a tile of a lower level and a nearer tile below', () => {
    // A 2x2 grid with a wide top right, and a child inside the top left.
    const topLeft = box(1, { x: 0, y: 0, w: 100 })
    const topRight = box(2, { x: 100, y: 0, w: 200 })
    const tiles = [
      topLeft,
      topRight,
      box(3, { x: 0, y: 60, w: 60 }),
      box(4, { x: 60, y: 60, w: 120 }),
      box(5, { x: 55, y: 5, w: 40, h: 40, level: 2 }),
    ]

    expect(nextTile(tiles, topLeft, 'ArrowRight')).toBe(topRight)
  })

  it('moves to the nearest tile of the same level, and stops at the edge', () => {
    const { tiles } = nestedTiles([dir(1, 50), dir(2, 50)], () => [dir(3, 50)], 2, { box: BOX })
    const [left, right] = tiles

    expect(nextTile(tiles, left, 'ArrowRight')).toBe(right)
    expect(nextTile(tiles, right, 'ArrowRight')).toBeUndefined()
  })
})
