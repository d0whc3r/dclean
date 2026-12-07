import { api } from '@dclean/api'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'

import { cachesQuery } from '@/features/caches/queries'
import { candidatesQuery } from '@/features/cleanup/queries'
import { stateQuery } from '@/lib/section-queries'

import { rulesQuery } from './queries'

/** Switches a rule on or off through `[rules] disabled` in config.toml. */
const RULE_TOGGLE = ['set-rule-enabled']

/**
 * Switches a rule on or off. The switch moves at once; a failed call reads the rules again.
 * It does not read the tool caches again, because `list_caches` measures each cache on disk.
 */
export function useSetRuleEnabled() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationKey: RULE_TOGGLE,
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) =>
      api.setRuleEnabled(id, enabled),
    onMutate: async ({ id, enabled }) => {
      await queryClient.cancelQueries({ queryKey: rulesQuery.queryKey })
      queryClient.setQueryData(rulesQuery.queryKey, (rules) =>
        rules?.map((rule) => (rule.id === id ? { ...rule, enabled } : rule)),
      )
    },
    onSuccess: (_result, { id, enabled }) => {
      if (!enabled) {
        // The app dropped the caches of the rule; drop them here too.
        queryClient.setQueryData(cachesQuery.queryKey, (caches) =>
          caches?.filter((cache) => cache.rule_id !== id),
        )
      }
      toast(enabled ? 'The rule is on. Rescan to see what it finds.' : 'The rule is off.')
    },
    onError: (error) => toast(`The rule did not change: ${error.message}`),
    onSettled: () => {
      // A read during another toggle could bring back the old state of that rule.
      if (queryClient.isMutating({ mutationKey: RULE_TOGGLE }) > 1) {
        return
      }
      for (const query of [rulesQuery, candidatesQuery, stateQuery]) {
        void queryClient.invalidateQueries({ queryKey: query.queryKey })
      }
    },
  })
}

/**
 * A change of the rule files in `rules.d`: save, delete, approve, or import. On success it shows
 * `done` and reads the rules, the candidates, and the state again; the caller shows the error.
 */
export function useRuleChange<T>(
  change: (input: T) => Promise<unknown>,
  done: (input: T) => string,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: change,
    onSuccess: (_result, input) => {
      toast(done(input))
      for (const query of [rulesQuery, candidatesQuery, stateQuery]) {
        void queryClient.invalidateQueries({ queryKey: query.queryKey })
      }
    },
  })
}
