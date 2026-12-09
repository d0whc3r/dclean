import type { Candidate } from '@dclean/api'
import { Card, CardContent, CardHeader, CardTitle } from '@dclean/ui/components/card'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@dclean/ui/components/table'
import { useQuery } from '@tanstack/react-query'
import { Info } from 'lucide-react'

import { PathText, RuleCell } from '@/components/data'
import { formatBytes, formatCount, sumCleanable } from '@/lib/format'
import { scanProgressQuery } from '@/lib/scan-events'

const SHOWN = 20

/**
 * The candidate previews of the running scan, largest first and read-only: their sizes are the
 * tree sizes, and the app refuses a cleanup until the scan ends.
 */
export function PartialResults({ candidates }: { candidates: Candidate[] }) {
  const unreadable = useQuery(scanProgressQuery).data?.unreadable ?? 0
  const more = candidates.length - SHOWN

  return (
    <Card className="col-span-full">
      <CardHeader>
        <CardTitle>
          <span className="measured">{formatCount(candidates.length)}</span> candidates so far,{' '}
          <span className="measured">{formatBytes(sumCleanable(candidates))}</span> (partial),{' '}
          <span className="measured">{formatCount(unreadable)}</span> unreadable
        </CardTitle>
      </CardHeader>
      <CardContent className="grid gap-3">
        <p role="status" className="flex items-center gap-2 text-info">
          <Info aria-hidden="true" className="size-4 shrink-0" />
          <span>
            <b className="font-medium">Partial:</b> the scan is still running. Totals are not final.
            Cleaning unlocks when the scan ends.
          </span>
        </p>
        {candidates.length === 0 ? (
          <p className="text-muted-foreground">No build artifacts found yet.</p>
        ) : (
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead className="text-right">Size</TableHead>
                <TableHead>Rule</TableHead>
                <TableHead>Path</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {candidates.slice(0, SHOWN).map((c) => (
                <TableRow key={c.path}>
                  <TableCell className="text-right measured">{formatBytes(c.size)}</TableCell>
                  <TableCell>
                    <RuleCell ecosystem={c.ecosystem}>{c.rule_name}</RuleCell>
                  </TableCell>
                  <TableCell>
                    <PathText path={c.path} />
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
        {more > 0 && (
          <p className="text-muted-foreground">
            <span className="measured">{formatCount(more)}</span> more
          </p>
        )}
      </CardContent>
    </Card>
  )
}
