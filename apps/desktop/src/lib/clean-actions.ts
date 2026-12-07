import { api, type CleanResult, type ExcludeKind, type Method } from '@dclean/api'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'

import { formatBytes, splitPath } from './format.ts'

export function cleanMessage(results: CleanResult[], method: Method): string {
  const done = results.filter((result) => result.ok)
  const failed = results.filter((result) => !result.ok)
  const freed = formatBytes(done.reduce((sum, result) => sum + result.freed_bytes, 0))
  const first = done[0]
  const what =
    done.length === 1 && first !== undefined ? splitPath(first.path).name : `${done.length} folders`
  const parts: string[] = []
  if (done.length > 0) {
    parts.push(
      method === 'trash'
        ? `Moved ${what} to the Trash, ${freed} freed.`
        : `Deleted ${what} permanently, ${freed} freed.`,
    )
  }
  const failure = failed[0]
  if (failure !== undefined) {
    parts.push(`${failed.length} could not be cleaned: ${failure.error ?? 'no reason given'}.`)
  }
  return parts.join(' ')
}

/** Moves paths to the Trash or deletes them, then reads every result again. */
export function useClean() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ paths, method }: { paths: string[]; method: Method }) =>
      api.clean(paths, method),
    onSuccess: (results, { method }) => toast(cleanMessage(results, method)),
    onError: (error) => toast(`Nothing was cleaned: ${error.message}`),
    onSettled: () => queryClient.invalidateQueries(),
  })
}

/** Adds a path to `ignored` or `protected` in config.toml. */
export function useExclude() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ path, kind }: { path: string; kind: ExcludeKind }) =>
      api.excludePath(path, kind),
    onSuccess: (_result, { path, kind }) =>
      toast(
        kind === 'ignore'
          ? `dclean will not propose ${splitPath(path).name} again.`
          : `dclean keeps ${splitPath(path).name} out of every scan.`,
      ),
    onError: (error) => toast(`The config did not change: ${error.message}`),
    onSettled: () => queryClient.invalidateQueries(),
  })
}

/** Switches a rule on or off through `[rules] disabled` in config.toml. */
export function useSetRuleEnabled() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) =>
      api.setRuleEnabled(id, enabled),
    onSuccess: (_result, { enabled }) =>
      toast(enabled ? 'The rule is on. Rescan to see what it finds.' : 'The rule is off.'),
    onError: (error) => toast(`The rule did not change: ${error.message}`),
    onSettled: () => queryClient.invalidateQueries(),
  })
}

/** Runs the official clean command of the rule of a path. The caller shows the output. */
export function useRunCommand() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (path: string) => api.runCleanCommand(path),
    onSuccess: (output) =>
      toast(
        output.status === 0
          ? `${output.command} finished.`
          : `${output.command} failed. The output shows why.`,
      ),
    onError: (error) => toast(`The command did not run: ${error.message}`),
    onSettled: () => queryClient.invalidateQueries(),
  })
}
