import type { AppSize, InstalledApp, Scope, Source } from '@dclean/api'

/** An installed app with its sizes; the sizes are `undefined` until the app is measured. */
export interface AppRow extends InstalledApp {
  app_bytes: number | null | undefined
  leftover_bytes: number | undefined
  /** The app and its leftovers; `undefined` until the app is measured. */
  total: number | undefined
}

export interface AppFilter {
  scopes: readonly Scope[]
  /** An empty kind shows every kind. */
  kind: Source | ''
  minBytes: number
}

/** System apps stay hidden until the user shows them. */
export const DEFAULT_APP_FILTER: AppFilter = { scopes: ['user', 'root'], kind: '', minBytes: 0 }

export const SCOPE_LABEL: Record<Scope, string> = {
  user: 'User',
  root: 'Admin',
  system: 'System',
}

export const SOURCE_LABEL: Record<Source, string> = {
  bundle: 'App bundle',
  desktop: 'Desktop entry',
  flatpak: 'Flatpak',
  snap: 'Snap',
  brew: 'Homebrew',
  deb: 'Debian package',
  rpm: 'RPM package',
  pacman: 'Pacman package',
  appimage: 'AppImage',
}

/** The apps with their sizes from `sizes`, when they are measured. */
export function appRows(apps: readonly InstalledApp[], sizes?: readonly AppSize[]) {
  const byPath = new Map(sizes?.map((size) => [size.path, size]))
  return apps.map((app): AppRow => {
    const size = byPath.get(app.path)
    return {
      ...app,
      app_bytes: size?.app_bytes,
      leftover_bytes: size?.leftover_bytes,
      total: size === undefined ? undefined : (size.app_bytes ?? 0) + size.leftover_bytes,
    }
  })
}

/** The rows that pass `filter`. A minimum size hides the apps that are not measured yet. */
export function filterApps(rows: readonly AppRow[], filter: AppFilter): AppRow[] {
  const ofKind = (row: AppRow) => filter.kind === '' || row.source === filter.kind
  const bigEnough = (row: AppRow) => filter.minBytes === 0 || (row.total ?? 0) >= filter.minBytes
  return rows.filter((row) => filter.scopes.includes(row.scope) && ofKind(row) && bigEnough(row))
}
