import type { StaleExperiment } from '@dclean/api'
import { Card, CardContent, CardHeader, CardTitle } from '@dclean/ui/components/card'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@dclean/ui/components/table'

import { PathText } from '@/components/data'
import { formatBytes, formatCount } from '@/lib/format'

/**
 * The folders named `tries`, `experiments`, or `worktrees` with no write for 30 days, largest
 * first. It is a report only: the match is by name, so dclean offers no clean action.
 */
export function ExperimentsPanel({ experiments }: { experiments: StaleExperiment[] | undefined }) {
  if (experiments === undefined || experiments.length === 0) {
    return null
  }
  const bytes = experiments.reduce((sum, e) => sum + e.size, 0)
  const oldest = Math.max(...experiments.map((e) => e.days_unwritten))
  const folders = experiments.length === 1 ? 'folder' : 'folders'

  return (
    <Card className="col-span-full">
      <CardHeader>
        <CardTitle>Stale experiments</CardTitle>
      </CardHeader>
      <CardContent className="grid gap-3">
        <p className="text-sm">
          {formatCount(experiments.length)} scratch {folders} hold {formatBytes(bytes)}. The oldest
          has no write for {formatCount(oldest)} days.
        </p>
        <p className="text-sm text-muted-foreground">
          dclean finds these folders by their name only (tries, experiments, or worktrees), so it
          offers no clean action. Check each folder, and remove it yourself if you do not need it.
        </p>
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead className="text-right">Size</TableHead>
              <TableHead className="text-right">Days unwritten</TableHead>
              <TableHead>Path</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {experiments.map((e) => (
              <TableRow key={e.path}>
                <TableCell className="text-right measured">{formatBytes(e.size)}</TableCell>
                <TableCell className="text-right measured">
                  {formatCount(e.days_unwritten)}
                </TableCell>
                <TableCell className="whitespace-normal">
                  <PathText path={e.path} />
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </CardContent>
    </Card>
  )
}
