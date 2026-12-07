import { describe, expect, it } from 'vitest'

import { formatBytes, percent, sizeParts, splitPath } from './format.ts'

describe('format', () => {
  it('writes sizes in binary units with one decimal', () => {
    expect(formatBytes(512)).toBe('512 B')
    expect(formatBytes(1536)).toBe('1.5 KiB')
    expect(sizeParts(76.1 * 1024 ** 3)).toEqual({ value: '76.1', unit: 'GiB' })
  })

  it('rounds a share and survives an empty whole', () => {
    expect(percent(1, 3)).toBe('33%')
    expect(percent(1, 0)).toBe('0%')
  })

  it('splits the last name off a path', () => {
    expect(splitPath('/a/b/target')).toEqual({ dir: '/a/b/', name: 'target' })
  })
})
