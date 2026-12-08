import { expect, it } from 'vitest'

import { fillHeight, MIN_TABLE_HEIGHT } from './fill-height'

it('gives the scroll box the height left between the content above and below it', () => {
  expect(fillHeight({ viewport: 900, top: 200, below: 100 })).toBe(600)
})

it('keeps the minimum height when the window is too short', () => {
  expect(fillHeight({ viewport: 400, top: 200, below: 100 })).toBe(MIN_TABLE_HEIGHT)
})
