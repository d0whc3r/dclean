import type { DuplicateFile, Duplicates } from '@dclean/api'
import { describe, expect, it } from 'vitest'

import { canRemove, canSelect, defaultSelection, selectedBytes, toggle } from './selection'

function file(path: string, ino: number): DuplicateFile {
  return { path, len: 10, dev: 1, ino, modified_secs: 0, reference: false }
}

const found: Duplicates = {
  roots: ['/w'],
  references: [],
  groups: [
    { len: 10, hash: 'a', files: [file('/w/a', 1), file('/w/b', 2)] },
    { len: 10, hash: 'c', files: [file('/w/c', 3), file('/w/d', 4), file('/w/e', 5)] },
  ],
  hard_links: [{ len: 10, paths: ['/w/h', '/w/h2'] }],
  unreadable: [],
  errors: 0,
  changed: 0,
}

describe('defaultSelection', () => {
  it('selects nothing', () => {
    expect(defaultSelection().size).toBe(0)
    expect(canRemove(found, defaultSelection())).toBe(false)
  })
})

describe('canRemove', () => {
  it('allows a move once a member is selected', () => {
    const picked = toggle(defaultSelection(), '/w/a')
    expect(canRemove(found, picked)).toBe(true)
    expect(selectedBytes(found, picked)).toBe(10)
  })

  it('refuses while a group has every member selected', () => {
    const all = ['/w/c', '/w/d', '/w/e'].reduce(
      (sel, path) => toggle(sel, path),
      defaultSelection(),
    )
    expect(canRemove(found, all)).toBe(false)
    expect(canRemove(found, toggle(all, '/w/e'))).toBe(true)
  })
})

describe('canSelect', () => {
  it('never selects a hard link', () => {
    expect(canSelect(found, '/w/h')).toBe(false)
    expect(canSelect(found, '/w/h2')).toBe(false)
    expect(canSelect(found, '/w/a')).toBe(true)
  })

  it('does not count an unknown path as a member', () => {
    expect(canRemove(found, toggle(defaultSelection(), '/w/h'))).toBe(false)
  })
})
