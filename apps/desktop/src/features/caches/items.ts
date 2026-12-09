import type { Candidate, ItemEntry, ItemList } from '@dclean/api'

/** A checked row, with its table. */
export type Checked = { list: ItemList; row: ItemEntry }

/** The key of a row in the set of checked rows: its table and its values. */
export function rowKey(list: ItemList, row: ItemEntry): string {
  return [list.name, ...row.values].join('\u0000')
}

/**
 * What a checked row does: the command of its table with each `<field>` replaced by the value of
 * the row, or the subfolder that goes to the Trash.
 */
export function target(cache: Candidate, { list, row }: Checked): string {
  if (list.format === 'subfolders') {
    return `${cache.path}/${row.values[0] ?? ''}`
  }
  return list.fields.reduce(
    (command, field, i) => command.split(`<${field}>`).join(row.values[i] ?? ''),
    list.remove ?? '',
  )
}

export const FOR_GOOD =
  'The tool removes the item for good: it does not go to the Trash, and you cannot undo this.'

/** The set of checked rows with these keys checked or unchecked. */
export function toggled(keys: ReadonlySet<string>, change: string[], on: boolean): Set<string> {
  const next = new Set(keys)
  for (const key of change) {
    if (on) {
      next.add(key)
    } else {
      next.delete(key)
    }
  }
  return next
}
