import type { Candidate, StaleExperiment } from '@dclean/api'
import { buttonVariants } from '@dclean/ui/components/button'
import { Card, CardAction, CardContent, CardHeader, CardTitle } from '@dclean/ui/components/card'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@dclean/ui/components/table'
import { SafetyBadge } from '@dclean/ui/patterns/safety'
import { Link } from '@tanstack/react-router'

import { PathText, RuleCell } from '@/components/data'
import { formatBytes, formatCount } from '@/lib/format'

import { ExperimentsPanel } from './ExperimentsPanel'

const SHOWN = 6

/** The six largest items of the cleanup list and the tool caches together, then the stale experiments. */
export function LargestPanel({
  candidates,
  caches,
  experiments,
}: {
  candidates: Candidate[]
  caches: Candidate[]
  experiments: StaleExperiment[] | undefined
}) {
  const items = [
    ...candidates.map((item) => ({ item, to: '/cleanup' as const })),
    ...caches.map((item) => ({ item, to: '/caches' as const })),
  ]
    .toSorted((a, b) => b.item.size - a.item.size)
    .slice(0, SHOWN)

  return (
    <>
      <Card className="col-span-full">
        <CardHeader>
          <CardTitle>Largest items</CardTitle>
          <CardAction>
            <Link
              to="/cleanup"
              className="text-foreground/80 underline decoration-input hover:text-primary"
            >
              All {formatCount(candidates.length)}
            </Link>
          </CardAction>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead className="text-right">Size</TableHead>
                <TableHead>Rule</TableHead>
                <TableHead>Safety</TableHead>
                <TableHead>Path</TableHead>
                <TableHead className="w-px">
                  <span className="sr-only">Action</span>
                </TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {items.map(({ item, to }) => (
                <TableRow key={item.path}>
                  <TableCell className="text-right measured">{formatBytes(item.size)}</TableCell>
                  <TableCell>
                    <RuleCell ecosystem={item.ecosystem}>{item.rule_name}</RuleCell>
                  </TableCell>
                  <TableCell>
                    <SafetyBadge safety={item.safety} />
                  </TableCell>
                  <TableCell className="whitespace-normal">
                    <PathText path={item.path} />
                  </TableCell>
                  <TableCell className="text-right">
                    <Link
                      to={to}
                      search={to === '/cleanup' ? { path: item.path } : undefined}
                      aria-label={`Review ${item.path}`}
                      className={buttonVariants({ variant: 'outline', size: 'sm' })}
                    >
                      Review
                    </Link>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>
      <ExperimentsPanel experiments={experiments} />
    </>
  )
}
