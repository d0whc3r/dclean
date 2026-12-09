import type { Candidate, ContainerEngine } from '@dclean/api'

/** The container engine of a cache row, or null for a cache folder. */
export function engineOf(cache: Candidate): ContainerEngine | null {
  return cache.guard?.kind === 'container_engine' ? cache.guard : null
}
