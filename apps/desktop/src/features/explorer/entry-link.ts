import type { Candidate, InstalledApp, PathCrumb } from '@dclean/api'

/** The section that cleans an entry of the Explorer, with the path it opens there. */
export interface EntryLink {
  to: '/cleanup' | '/caches' | '/apps'
  path: string
}

/** The path of a child of the folder of `crumbs`. The first crumb is the scan root. */
export function childPath(crumbs: readonly PathCrumb[], name: string): string {
  return [...crumbs.map((crumb) => crumb.name), name].join('/').replaceAll(/\/{2,}/gu, '/')
}

/**
 * The folders above the absolute path `root`, outermost first, each with its name and path, and
 * the name of `root` itself.
 */
export function parentFolders(root: string): {
  parents: { name: string; path: string }[]
  name: string
} {
  const sep = root.includes('\\') ? '\\' : '/'
  const parts = root.split(sep)
  // A trailing separator, as in `/` or `C:\`, names no folder.
  while (parts.length > 1 && parts.at(-1) === '') {
    parts.pop()
  }
  const parents = parts.slice(0, -1).map((name, index) => {
    const path = parts.slice(0, index + 1).join(sep)
    // The first part of `/home` is empty, and the first part of `C:\Users` is a drive.
    const top = path === '' || path.endsWith(':')
    return { name: name === '' ? sep : name, path: top ? path + sep : path }
  })
  const name = parts.at(-1) ?? ''
  return { parents, name: name === '' ? root : name }
}

/**
 * Where an entry is cleaned: Cleanup for a candidate, Tool caches for a cache, Apps for an
 * installed app, or null for an entry that is none of them.
 */
export function entryLink(
  path: string,
  candidates: readonly Candidate[],
  caches: readonly Candidate[],
  apps: readonly InstalledApp[],
): EntryLink | null {
  if (candidates.some((candidate) => candidate.path === path)) {
    return { to: '/cleanup', path }
  }
  if (caches.some((cache) => cache.path === path)) {
    return { to: '/caches', path }
  }
  if (apps.some((app) => app.path === path)) {
    return { to: '/apps', path }
  }
  return null
}
