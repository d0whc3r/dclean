import type { DuplicateGroup } from '@dclean/api'
import { describe, expect, it } from 'vitest'

import { categoryOf, commonFolder, reclaimable, sections } from './grouping'

const MIB = 1024 * 1024
const DAY = 86_400
const NOW = 1000 * DAY

function group(hash: string, len: number, paths: string[], ageDays = 0): DuplicateGroup {
  return {
    len,
    hash,
    files: paths.map((path, ino) => ({
      path,
      len,
      dev: 1,
      ino,
      modified_secs: NOW - ageDays * DAY,
      reference: false,
    })),
  }
}

describe('categoryOf', () => {
  it.each([
    ['/w/a.JPG', 'media'],
    ['/w/b.tar.gz', 'archives'],
    ['/w/c.pdf', 'documents'],
    ['/w/d.rs', 'code'],
    ['/w/target/e.rlib', 'build'],
    ['/w/f.unknown', 'other'],
    ['/w/.hidden', 'other'],
    ['/w/Makefile', 'other'],
  ])('puts %s in %s', (path, category) => {
    expect(categoryOf(group('h', 1, [path]))).toBe(category)
  })
})

describe('sections', () => {
  const photos = group('a', 2 * MIB, ['/w/photos/a.jpg', '/w/photos/b.jpg'], 5)
  const songs = group('b', 3 * MIB, ['/w/music/a.mp3', '/w/old/a.mp3', '/w/x/a.mp3'], 400)
  const report = group('c', 20 * MIB, ['/w/docs/r.pdf', '/w/mail/r.pdf'], 100)
  const all = [photos, songs, report]

  it('counts the reclaimable bytes of a group: every copy but one', () => {
    expect(reclaimable(songs)).toBe(6 * MIB)
  })

  it('keeps one section without a label when nothing groups', () => {
    expect(sections(all, 'none', NOW)).toEqual([
      { label: '', reclaimable: 28 * MIB, count: 3, groups: all },
    ])
  })

  it('counts every group of a section but keeps only those among the first `limit`', () => {
    const many = Array.from({ length: 201 }, (_, i) =>
      group(`m${i}`, MIB, [`/w/m/${i}.jpg`, `/w/n/${i}.jpg`]),
    )
    const [media, docs] = sections([...many, report], 'category', NOW, 200)
    expect(media?.label).toBe('Media')
    expect(media?.count).toBe(201)
    expect(media?.reclaimable).toBe(201 * MIB)
    expect(media?.groups).toHaveLength(200)
    expect(docs).toBeUndefined()
  })

  it('groups by category, the most reclaimable first', () => {
    expect(sections(all, 'category', NOW).map((s) => [s.label, s.reclaimable])).toEqual([
      ['Documents', 20 * MIB],
      ['Media', 8 * MIB],
    ])
  })

  it('groups by the folder that holds every copy', () => {
    expect(commonFolder(photos)).toBe('/w/photos')
    expect(commonFolder(group('d', 1, ['/a/x', '/b/x']))).toBe('/')
    expect(sections(all, 'folder', NOW).map((s) => s.label)).toEqual(['/w', '/w/photos'])
  })

  it('groups by size range', () => {
    expect(sections(all, 'size', NOW).map((s) => s.label)).toEqual(['10 to 100 MiB', '1 to 10 MiB'])
  })

  it('groups by the age of the newest copy', () => {
    expect(sections(all, 'age', NOW).map((s) => [s.label, s.groups.length])).toEqual([
      ['Changed in the last year', 1],
      ['Older than a year', 1],
      ['Changed in the last 30 days', 1],
    ])
  })
})
