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
