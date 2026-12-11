import { describe, expect, it } from 'vitest'

import { follow, sync, visit } from './folder-history.ts'

describe('the folder history', () => {
  it('drops the folders after the current one on a new visit', () => {
    expect(visit({ nodes: [0, 1, 2], at: 1 }, 5)).toEqual({ nodes: [0, 1, 5], at: 2 })
  })

  it('takes a URL change to the folder before or after as a step, and any other as a visit', () => {
    const history = { nodes: [0, 1, 2], at: 1 }

    expect(follow(history, 0)).toEqual({ nodes: [0, 1, 2], at: 0 })
    expect(follow(history, 2)).toEqual({ nodes: [0, 1, 2], at: 2 })
    expect(follow(history, 7)).toEqual({ nodes: [0, 1, 7], at: 2 })
  })

  it('waits for the URL of a move that the Explorer started', () => {
    const moving = { nodes: [0, 1, 0], at: 2, pending: 0 }

    expect(sync(moving, 1)).toBe(moving)
    expect(sync(moving, 0)).toEqual({ nodes: [0, 1, 0], at: 2 })
  })
})
