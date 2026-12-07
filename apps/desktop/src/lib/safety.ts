import type { Safety } from '@dclean/ui/patterns/safety'
import type { Row, RowData } from '@tanstack/react-table'

import type { Features } from '@/components/data-table/features'

const RANK: Record<Safety, number> = { safe: 0, caution: 1, dangerous: 2 }

/** The `sortFn` of a safety column: from safe to dangerous. */
export function sortBySafety<T extends RowData>(
  a: Row<Features, T>,
  b: Row<Features, T>,
  id: string,
): number {
  return RANK[a.getValue<Safety>(id)] - RANK[b.getValue<Safety>(id)]
}
