import type { PlanItem } from '@dclean/api'
import { describe, expect, it } from 'vitest'

import { canSelect, defaultSelection } from './plan'

function item(path: string, confidence: PlanItem['confidence'], needs_root = false): PlanItem {
  return { path, size: 1, confidence, needs_root, dev: 1, ino: 1, partial: null }
}

describe('defaultSelection', () => {
  it('selects the high-confidence items that need no root', () => {
    const items = [
      item('/Applications/A.app', 'high'),
      item('/Library/A', 'high', true),
      item('/u/Library/Caches/A', 'medium'),
      item('/u/Library/Logs/A Helper', 'low'),
    ]
    expect(defaultSelection(items)).toEqual({ '/Applications/A.app': true })
  })
})

describe('canSelect', () => {
  it('refuses an item that needs root', () => {
    expect(canSelect(item('/Library/A', 'high', true))).toBe(false)
    expect(canSelect(item('/u/A', 'low'))).toBe(true)
  })
})
