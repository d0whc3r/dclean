import type { Candidate, InstalledApp } from '@dclean/api'
import { describe, expect, it } from 'vitest'

import { childPath, entryLink, parentFolders } from './entry-link'

function candidate(path: string): Candidate {
  return {
    path,
    size: 1,
    logical_bytes: 0,
    reclaimable_bytes: 0,
    estimated: false,
    size_notes: [],
    rule_id: 'node',
    rule_name: 'node_modules',
    ecosystem: 'node',
    safety: 'safe',
    marker: 'package.json',
    clean_cmd: null,
    docs_url: null,
    items: [],
    restore: 'npm install',
    report_only: false,
    project: null,
    group: { key: '/', name: '', source: 'folder', checkout: null, reason: null },
    guard: null,
  }
}

describe('entryLink', () => {
  const candidates = [candidate('/p/app/node_modules')]
  const caches = [candidate('/home/u/.npm')]
  const app: InstalledApp = {
    id: 'com.example.a',
    name: 'A',
    version: null,
    path: '/Applications/A.app',
    source: 'bundle',
    package: null,
    scope: 'user',
  }

  it('links a candidate to Cleanup and a cache to Tool caches', () => {
    expect(entryLink('/p/app/node_modules', candidates, caches, [app])).toEqual({
      to: '/cleanup',
      path: '/p/app/node_modules',
    })
    expect(entryLink('/home/u/.npm', candidates, caches, [app])).toEqual({
      to: '/caches',
      path: '/home/u/.npm',
    })
  })

  it('links an installed app to Apps', () => {
    expect(entryLink('/Applications/A.app', candidates, caches, [app])).toEqual({
      to: '/apps',
      path: '/Applications/A.app',
    })
  })

  it('gives no link to an entry that is none of them', () => {
    expect(entryLink('/p/app/src', candidates, caches, [app])).toBeNull()
  })
})

describe('childPath', () => {
  it('joins the crumbs from the scan root and the name', () => {
    const crumbs = [
      { node: 0, name: '/p' },
      { node: 1, name: 'app' },
    ]
    expect(childPath(crumbs, 'node_modules')).toBe('/p/app/node_modules')
    expect(childPath([{ node: 0, name: '/' }], 'tmp')).toBe('/tmp')
  })
})

describe('parentFolders', () => {
  it('lists the folders above a Unix path, outermost first', () => {
    expect(parentFolders('/home/u/w')).toEqual({
      parents: [
        { name: '/', path: '/' },
        { name: 'home', path: '/home' },
        { name: 'u', path: '/home/u' },
      ],
      name: 'w',
    })
  })

  it('lists the folders above a Windows path from its drive', () => {
    expect(parentFolders('C:\\Users\\u')).toEqual({
      parents: [
        { name: 'C:', path: 'C:\\' },
        { name: 'Users', path: 'C:\\Users' },
      ],
      name: 'u',
    })
  })

  it('has none above the top folder', () => {
    expect(parentFolders('/')).toEqual({ parents: [], name: '/' })
  })
})
