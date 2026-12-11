import { api } from '@dclean/api'
import { useQuery } from '@tanstack/react-query'

/** The query of the Git state of `path`, read again each time a view needs it. */
export const gitStateQuery = (path: string) => ({
  queryKey: ['git-state', path],
  queryFn: () => api.gitState(path),
  staleTime: 0,
  // A failed read says at once that the state is unknown.
  retry: false,
})

/** The text for a Git state that could not be read. */
export function unknownWork(error: unknown): string {
  return `the Git state is unknown: ${error instanceof Error ? error.message : String(error)}`
}

/**
 * The Git work of `path` for a confirmation that already asks: `pending` while it reads, then the
 * text that names the work, or why the state is unknown, or null when there is none.
 */
export function useGitWork(path: string | null): { pending: boolean; work: string | null } {
  const query = useQuery({ ...gitStateQuery(path ?? ''), enabled: path !== null })
  if (path === null) {
    return { pending: false, work: null }
  }
  if (query.isPending) {
    return { pending: true, work: null }
  }
  if (query.isError) {
    return { pending: false, work: unknownWork(query.error) }
  }
  return { pending: false, work: query.data?.work ?? null }
}
