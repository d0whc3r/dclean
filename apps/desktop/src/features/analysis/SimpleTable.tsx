import {
  Table,
  TableBody,
  TableCaption,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@dclean/ui/components/table'
import type { ReactNode } from 'react'

export interface Row {
  key: string
  cells: ReactNode[]
}

/** A plain semantic table. The first column aligns left; the others hold numbers and align right. */
export function SimpleTable({
  caption,
  head,
  rows,
  empty,
}: {
  caption: string
  head: string[]
  rows: Row[]
  empty: string
}) {
  if (rows.length === 0) {
    return <p className="text-muted-foreground">{empty}</p>
  }
  return (
    <Table>
      <TableCaption className="sr-only">{caption}</TableCaption>
      <TableHeader>
        <TableRow>
          {head.map((h, i) => (
            <TableHead key={h} className={i > 0 ? 'text-right' : undefined}>
              {h}
            </TableHead>
          ))}
        </TableRow>
      </TableHeader>
      <TableBody>
        {rows.map((row) => (
          <TableRow key={row.key}>
            {row.cells.map((cell, i) => (
              // The cells of a row have a fixed order, so the index is a stable key.
              // oxlint-disable-next-line react/no-array-index-key
              <TableCell key={i} className={i > 0 ? 'text-right measured' : 'whitespace-normal'}>
                {cell}
              </TableCell>
            ))}
          </TableRow>
        ))}
      </TableBody>
    </Table>
  )
}
