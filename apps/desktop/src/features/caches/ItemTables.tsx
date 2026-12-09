import type { ItemList } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Checkbox } from '@dclean/ui/components/checkbox'

import { formatBytes } from '@/lib/format'

import { rowKey } from './items'

type Props = {
  checked: ReadonlySet<string>
  /** Checks or unchecks the rows of these keys. */
  onCheck: (keys: string[], on: boolean) => void
  /** The `remove_all` command of a table, if its rule has one. */
  removeAll: (list: ItemList) => string | null
  onRemoveAll: (list: ItemList) => void
}

/** The items of each table of a rule, one check box per row; the user checks rows of all tables. */
export function ItemTables({
  lists,
  ...props
}: Props & { lists: { data?: ItemList[]; error: Error | null; isPending: boolean } }) {
  if (lists.error !== null) {
    return <p role="alert">The items were not listed: {lists.error.message}</p>
  }
  if (lists.isPending || lists.data === undefined) {
    return <p className="text-sm">Listing the items…</p>
  }
  return (
    <fieldset className="flex min-h-0 min-w-0 flex-col gap-4 overflow-y-auto text-sm">
      <legend className="sr-only">Items to remove</legend>
      {lists.data.map((list) => (
        <ItemTable key={list.name} list={list} {...props} />
      ))}
    </fieldset>
  )
}

function ItemTable({ list, checked, onCheck, removeAll, onRemoveAll }: Props & { list: ItemList }) {
  const labels = list.rows.some((row) => row.label != null)
  const sizes = list.format === 'subfolders'
  // A subfolder row has one value, the path below the cache, and no placeholder.
  const columns = list.fields.length > 0 ? list.fields : ['folder']
  const keys = list.rows.map((row) => rowKey(list, row))
  const count = keys.filter((key) => checked.has(key)).length
  return (
    <section className="flex min-w-0 flex-col gap-1">
      <div className="flex min-w-0 items-center justify-between gap-2">
        <h3 className="min-w-0 font-medium wrap-anywhere">{list.name}</h3>
        {removeAll(list) != null && (
          <Button variant="outline" size="sm" onClick={() => onRemoveAll(list)}>
            Remove all {list.name}s
          </Button>
        )}
      </div>
      {list.error != null && <p role="alert">The items were not listed: {list.error}</p>}
      {list.error == null && list.rows.length === 0 && <p>The tool lists no item.</p>}
      {list.rows.length > 0 && (
        <table className="w-full table-fixed">
          <thead className="text-left text-muted-foreground">
            <tr>
              <th className="w-8 py-1">
                <Checkbox
                  aria-label={`All ${list.name}s`}
                  // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
                  checked={count === keys.length}
                  indeterminate={count > 0 && count < keys.length}
                  onCheckedChange={() => onCheck(keys, count < keys.length)}
                />
              </th>
              {columns.map((field) => (
                <th key={field} className="font-normal">
                  {field}
                </th>
              ))}
              {labels && <th className="font-normal">label</th>}
              {sizes && <th className="w-24 text-right font-normal">size</th>}
            </tr>
          </thead>
          <tbody>
            {list.rows.map((row, r) => {
              const key = keys[r] ?? ''
              return (
                <tr key={key} className="border-t align-top">
                  <td className="py-1">
                    <Checkbox
                      aria-label={`${list.name} ${row.values.join(' ')}`}
                      // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
                      checked={checked.has(key)}
                      onCheckedChange={(on) => onCheck([key], on)}
                    />
                  </td>
                  {row.values.map((value, i) => (
                    <td key={columns[i] ?? i} className="min-w-0 py-1 pr-2 wrap-anywhere">
                      {value}
                    </td>
                  ))}
                  {labels && <td className="min-w-0 py-1 pr-2 wrap-anywhere">{row.label}</td>}
                  {sizes && (
                    <td className="py-1 text-right measured">
                      {row.size == null ? 'none' : formatBytes(row.size)}
                    </td>
                  )}
                </tr>
              )
            })}
          </tbody>
        </table>
      )}
    </section>
  )
}
