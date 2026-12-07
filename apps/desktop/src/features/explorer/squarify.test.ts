import { describe, expect, it } from 'vitest'

import { squarify } from './squarify.ts'

const BOX = { x: 0, y: 0, w: 960, h: 600 }

describe('squarify', () => {
  it('fills the box with one tile per item, each in proportion to its size', () => {
    const sizes = [600, 300, 200, 100, 50, 25, 0]
    const tiles = squarify(sizes, (size) => size, BOX)
    const total = sizes.reduce((sum, size) => sum + size, 0)

    expect(tiles).toHaveLength(6)
    for (const tile of tiles) {
      expect(tile.w * tile.h).toBeCloseTo((tile.item / total) * BOX.w * BOX.h, 3)
      expect(tile.x).toBeGreaterThanOrEqual(0)
      expect(tile.y).toBeGreaterThanOrEqual(0)
      expect(tile.x + tile.w).toBeLessThanOrEqual(BOX.w + 1e-6)
      expect(tile.y + tile.h).toBeLessThanOrEqual(BOX.h + 1e-6)
    }
  })

  it('returns no tiles when nothing has a size', () => {
    expect(squarify([0, 0], (size) => size, BOX)).toEqual([])
  })
})
