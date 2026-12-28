import {
  api,
  type ExcludeKind,
  type Exclusion,
  type ExclusionEntry,
  type PathState,
} from '@dclean/api'
import { queryOptions, useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'

import { useUndoExclusion } from '@/features/cleanup/clean-actions'
import { throwWhenEmpty } from '@/lib/section-queries'

export const exclusionsQuery = queryOptions({
  queryKey: ['exclusions'],
  queryFn: () => api.listExclusions(),
})

/** The saved paths and their epoch; no data until the first read. */
export function useExclusions() {
  return useQuery({ ...exclusionsQuery, throwOnError: throwWhenEmpty })
}

export const KIND_LABEL: Record<ExcludeKind, string> = { protect: 'Protected', ignore: 'Ignored' }
export const SCOPE: Record<ExcludeKind, string> = {
  protect: 'The folder and everything in it',
  ignore: 'This folder only',
}
export const STATE_LABEL: Record<PathState, string> = {
  present: 'Present',
  missing: 'Missing',
  unmounted: 'Volume not mounted',
}
export const REMOVAL_NOTE =
  'Matching items become eligible again at the next scan. dclean starts no cleanup.'

export type KindFilter = ExcludeKind | 'all'
export type StateFilter = PathState | 'all'

/** The entries that the path text `query`, `kind`, and `state` keep. */
export function filterEntries(
  entries: ExclusionEntry[],
  query: string,
  kind: KindFilter,
  state: StateFilter,
): ExclusionEntry[] {
  const needle = query.trim().toLowerCase()
  return entries
    .filter((entry) => kind === 'all' || entry.kind === kind)
    .filter((entry) => state === 'all' || entry.state === state)
    .filter((entry) => entry.path.toLowerCase().includes(needle))
}

/** One change of the list: add (`from` null), remove (`to` null), edit, or swap. */
export interface Change {
  from: Exclusion | null
  to: Exclusion | null
}

export function other(kind: ExcludeKind): ExcludeKind {
  return kind === 'protect' ? 'ignore' : 'protect'
}

/** The question of the confirm step and what the change does. */
export function describe({ from, to }: Change): { title: string; note: string } {
  if (from === null && to !== null) {
    return {
      title: `${to.kind === 'protect' ? 'Protect' : 'Ignore'} ${to.path}?`,
      note: `${SCOPE[to.kind]} leaves every scan and every list of candidates.`,
    }
  }
  if (from !== null && to === null) {
    return {
      title: `Remove ${from.path} from the ${KIND_LABEL[from.kind].toLowerCase()} paths?`,
      note: REMOVAL_NOTE,
    }
  }
  if (from !== null && to !== null && from.path === to.path) {
    const narrower = to.kind === 'ignore' ? ` ${REMOVAL_NOTE}` : ''
    return {
      title: `Make ${to.path} ${KIND_LABEL[to.kind].toLowerCase()}?`,
      note: `It covers ${SCOPE[to.kind].toLowerCase()} from now on.${narrower}`,
    }
  }
  return {
    title: `Replace ${from?.path} with ${to?.path}?`,
    note: `dclean saves the new path in place of the old one. ${REMOVAL_NOTE}`,
  }
}

/**
 * Saves one change against the list of `epoch`, then shows a toast with an Undo of #59. Both
 * refresh every query, so the list and the cleanup state show the new paths.
 */
export function useEditExclusion(epoch: number, onSaved: () => void) {
  const queryClient = useQueryClient()
  const undo = useUndoExclusion(
    () => 'Undone: the protected and ignored paths are back as they were.',
  )
  return useMutation({
    mutationFn: ({ from, to }: Change) => api.editExclusion(from, to, epoch),
    onSuccess: (change, { to }) => {
      onSaved()
      toast(to === null ? `Removed. ${REMOVAL_NOTE}` : `Saved ${change.added.join(', ')}.`, {
        action: { label: 'Undo', onClick: () => undo.mutate(change) },
      })
    },
    onSettled: () => queryClient.invalidateQueries(),
  })
}
