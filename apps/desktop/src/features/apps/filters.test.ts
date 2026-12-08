import type { InstalledApp } from '@dclean/api'
import { describe, expect, it } from 'vitest'

import { DEFAULT_APP_FILTER, appRows, filterApps } from './filters'

function app(name: string, patch: Partial<InstalledApp> = {}): InstalledApp {
  return {
    id: `org.example.${name}`,
    name,
    version: null,
    path: `/Applications/${name}.app`,
    source: 'bundle',
    package: null,
    scope: 'user',
    ...patch,
  }
}

const APPS = [
  app('Editor'),
  app('Office', { scope: 'root' }),
  app('Calculator', { scope: 'system' }),
  app('Maps', { source: 'flatpak', path: '/x/maps.desktop' }),
  app('Gedit', { source: 'deb', scope: 'root', path: '/usr/share/applications/gedit.desktop' }),
]
const SIZES = [
  { path: '/Applications/Editor.app', app_bytes: 700, leftover_bytes: 300, partial: null },
  { path: '/x/maps.desktop', app_bytes: null, leftover_bytes: 50, partial: null },
]

describe('appRows', () => {
  it('joins the sizes by path and leaves an unmeasured app without a total', () => {
    const rows = appRows(APPS, SIZES)
    expect(rows.map((row) => row.total)).toEqual([1000, undefined, undefined, 50, undefined])
    expect(appRows(APPS).every((row) => row.total === undefined)).toBe(true)
  })
})

describe('filterApps', () => {
  const rows = appRows(APPS, SIZES)
  const names = (filter = DEFAULT_APP_FILTER) => filterApps(rows, filter).map((row) => row.name)

  it('hides the system apps by default', () => {
    expect(names()).toEqual(['Editor', 'Office', 'Maps', 'Gedit'])
    expect(names({ ...DEFAULT_APP_FILTER, scopes: ['system'] })).toEqual(['Calculator'])
  })

  it('filters by kind and by minimum total size', () => {
    expect(names({ ...DEFAULT_APP_FILTER, kind: 'flatpak' })).toEqual(['Maps'])
    expect(names({ ...DEFAULT_APP_FILTER, kind: 'deb' })).toEqual(['Gedit'])
    expect(names({ ...DEFAULT_APP_FILTER, minBytes: 100 })).toEqual(['Editor'])
  })
})
