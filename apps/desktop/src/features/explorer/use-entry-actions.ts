import { api } from '@dclean/api'
import { useMutation } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { toast } from 'sonner'

import { useCandidateActions } from '@/features/cleanup/clean-actions'
import { useRuleFromFolder } from '@/features/rules/rule-from-folder'
import { useStartScan } from '@/lib/scan-actions'

import {
  READ_ONLY,
  findingActions,
  folderActions,
  linkActions,
  trashAction,
  type EntryAction,
} from './entry-actions'
import type { EntryInfo } from './findings'
import { useTrashEntry } from './trash-entry'

async function copyPath(path: string) {
  try {
    await navigator.clipboard.writeText(path)
    toast(`Copied ${path}`)
  } catch (error) {
    toast(`The path was not copied: ${String(error)}`)
  }
}

/**
 * The actions on the entries of the Explorer. Each one runs the operation and the checks of its
 * section: the jobs, the exclusions, and the guards of Cleanup, the rule editor, the scan, the
 * duplicate search, and the uninstall plan. An export turns every action off.
 */
export function useEntryActions({
  readOnly,
  onOpen,
  onDone,
}: {
  readOnly: boolean
  onOpen: (info: EntryInfo) => void
  /** Takes the rows of the queued or excluded paths out of the selection. */
  onDone: (paths: string[]) => void
}) {
  const navigate = useNavigate()
  const candidates = useCandidateActions(onDone)
  const rule = useRuleFromFolder()
  const scan = useStartScan()
  const trash = useTrashEntry()
  const reveal = useMutation({
    mutationFn: (path: string) => api.revealPath(path),
    onError: (error) => toast(`The file manager did not open: ${error.message}`),
  })

  function actionsOf(info: EntryInfo): EntryAction[] {
    const actions = [
      ...findingActions(info, {
        busy: candidates.busy,
        cleanItems: candidates.cleanItems,
        ignore: candidates.ignore,
        protect: candidates.protect,
        showInCleanup: (path) => void navigate({ to: '/cleanup', search: { project: path } }),
      }),
      ...linkActions(info, (to, path) => void navigate({ to, search: { path } })),
      ...folderActions(info, {
        open: () => onOpen(info),
        reveal: (path) => reveal.mutate(path),
        copy: (path) => void copyPath(path),
        newRule: rule.start,
        findDuplicates: (path) => void navigate({ to: '/duplicates', search: { root: path } }),
        scan: (path) => scan.mutate(path),
        ruleOff: rule.pending ? 'The rule draft is loading' : undefined,
        scanOff: scan.isPending ? 'The scan is starting' : undefined,
      }),
      ...trashAction(info, trash.confirm),
    ]
    return readOnly ? actions.map((action) => ({ ...action, off: READ_ONLY })) : actions
  }

  return { actionsOf, editor: rule.editor, dialog: trash.dialog, candidates }
}
