import { api, type Candidate, type ItemList } from '@dclean/api'
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@dclean/ui/components/alert-dialog'
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { useRemoveAllItems, useRemoveItems } from '@/lib/job-queries'

import { type Checked, FOR_GOOD, rowKey, target, toggled } from './items'
import { ItemTables } from './ItemTables'
import { RemoveAllStep } from './RemoveAllStep'

/**
 * The removal of items of a cache, such as Podman machines or model folders: each items table of
 * the rule lists its rows, and the confirmation removes the checked rows, with the command of
 * their table or by a move of each subfolder to the Trash. A table with a `remove_all` command
 * offers it after a second confirmation.
 */
export function RemoveItemDialog({
  cache,
  open,
  onClose,
}: {
  cache: Candidate
  open: boolean
  onClose: () => void
}) {
  const [checked, setChecked] = useState<ReadonlySet<string>>(new Set())
  const [all, setAll] = useState<ItemList | null>(null)
  const lists = useQuery({
    queryKey: ['items', cache.path],
    queryFn: () => api.listItems(cache.path),
    enabled: open,
    staleTime: 0,
    // A list command that failed fails again: the error tells the user what to fix.
    retry: false,
  })
  const remove = useRemoveItems()
  const removeAll = useRemoveAllItems()
  const allCommand = (list: ItemList) =>
    cache.items.find((t) => t.name === list.name)?.remove_all ?? null
  const picks: Checked[] = (lists.data ?? []).flatMap((list) =>
    list.rows.filter((row) => checked.has(rowKey(list, row))).map((row) => ({ list, row })),
  )
  // Before a row is checked, the warning fits the tables of the rule: the Trash when each lists
  // subfolders.
  const folder =
    picks.length === 0
      ? cache.items.every((t) => t.format === 'subfolders')
      : picks.every((p) => p.list.format === 'subfolders')
  const count = picks.length === 1 ? '1 item' : `${picks.length} items`
  const close = () => {
    setChecked(new Set())
    setAll(null)
    onClose()
  }
  const check = (keys: string[], on: boolean) =>
    setChecked((previous) => toggled(previous, keys, on))
  const confirm = () => {
    for (const list of lists.data ?? []) {
      const rows = picks.filter((p) => p.list === list).map((p) => p.row.values)
      if (rows.length > 0) {
        remove.mutate({ path: cache.path, table: list.name, rows })
      }
    }
    close()
  }
  return (
    <AlertDialog
      open={open}
      onOpenChange={(next) => {
        if (!next) {
          close()
        }
      }}
    >
      {/* The top stays in place, so a checked row that adds a line below does not move the boxes. */}
      <AlertDialogContent className="top-[5vh] max-h-[90vh] translate-y-0 grid-rows-[auto_minmax(0,1fr)_auto_auto] data-[size=default]:sm:max-w-2xl">
        {all == null ? (
          <>
            <AlertDialogHeader>
              <AlertDialogTitle>Remove items of {cache.rule_name}</AlertDialogTitle>
              <AlertDialogDescription>Check the items to remove.</AlertDialogDescription>
            </AlertDialogHeader>
            <ItemTables
              lists={lists}
              checked={checked}
              onCheck={check}
              removeAll={allCommand}
              onRemoveAll={setAll}
            />
            <RemovePlan cache={cache} picks={picks} folder={folder} />
            <AlertDialogFooter>
              <AlertDialogCancel>Cancel</AlertDialogCancel>
              <AlertDialogAction
                variant={folder ? 'default' : 'destructive'}
                disabled={picks.length === 0}
                onClick={confirm}
              >
                {folder ? `Move ${count} to Trash` : `Remove ${count}`}
              </AlertDialogAction>
            </AlertDialogFooter>
          </>
        ) : (
          <RemoveAllStep
            name={all.name}
            ruleName={cache.rule_name}
            command={allCommand(all) ?? ''}
            onCancel={() => setAll(null)}
            onConfirm={() => {
              removeAll.mutate({ path: cache.path, table: all.name })
              close()
            }}
          />
        )}
      </AlertDialogContent>
    </AlertDialog>
  )
}

/** What the confirmation does for each checked row, and whether it can be undone. */
function RemovePlan({
  cache,
  picks,
  folder,
}: {
  cache: Candidate
  picks: Checked[]
  folder: boolean
}) {
  return (
    <div className="flex min-w-0 flex-col gap-2 text-sm">
      {picks.length > 0 && (
        <ul className="flex max-h-40 min-w-0 flex-col gap-1 overflow-y-auto">
          {picks.map((pick) => (
            <li key={rowKey(pick.list, pick.row)} className="min-w-0">
              <code className="block rounded bg-muted px-2 py-1 text-xs wrap-anywhere">
                {target(cache, pick)}
              </code>
            </li>
          ))}
        </ul>
      )}
      <p>{folder ? 'The folder goes to the Trash, so you can restore it.' : FOR_GOOD}</p>
    </div>
  )
}
