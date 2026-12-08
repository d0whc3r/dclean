import { api } from '@dclean/api'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'

import { candidatesQuery, worktreesQuery } from './queries'

/** Check PRs, which runs `gh`, and the removal of worktrees, with a toast for each problem. */
export function useWorktreeActions(onRemoved: (paths: string[]) => void) {
  const queryClient = useQueryClient()
  const check = useMutation({
    mutationFn: () => api.checkWorktreePrs(),
    onSuccess: (rows) => queryClient.setQueryData(worktreesQuery.queryKey, rows),
  })
  const remove = useMutation({
    mutationFn: ({ paths, deleteBranch }: { paths: string[]; deleteBranch: boolean }) =>
      api.cleanWorktrees(paths, deleteBranch),
    onSuccess: (results) => {
      for (const r of results) {
        if (r.error !== null) {
          toast(r.error)
        }
      }
      onRemoved(results.filter((r) => r.ok).map((r) => r.path))
      void queryClient.invalidateQueries({ queryKey: worktreesQuery.queryKey })
      void queryClient.invalidateQueries({ queryKey: candidatesQuery.queryKey })
    },
  })
  return { check, remove }
}
