import { useKeptRows, type KeptRows } from '@/components/data-table/kept-rows'
import { useKeepKey } from '@/lib/scan-events'

const NO_ENTRIES: never[] = []

/** The entries of a folder, which keep their place until `key` changes, such as for another folder. */
export function useKeptEntries<T extends { name: string }>(
  query: { data?: T[]; isFetching: boolean },
  key: string,
): KeptRows<T> {
  const read = useKeepKey(query)
  return useKeptRows(
    query.data ?? NO_ENTRIES,
    (entry) => entry.name,
    read === null ? null : `${read} ${key}`,
  )
}
