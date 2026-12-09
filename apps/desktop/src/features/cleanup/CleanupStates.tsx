import { Button } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { useNavigate } from '@tanstack/react-router'
import { CircleCheck, ListFilter, TriangleAlert } from 'lucide-react'

import { EmptyState } from '@/components/data'
import { LinkedFilter } from '@/components/LinkedFilter'
import { ruleLinkNote } from '@/lib/links'
import { useStartScan } from '@/lib/scan-actions'

import { DEFAULT_FILTERS } from './filters'
import { setFilters } from './view'

/** The note of a link from a rule; Show all clears the rule filter and the link. */
export function RuleLinkNotice({ rule }: { rule: string | undefined }) {
  const navigate = useNavigate({ from: '/cleanup' })
  if (rule === undefined) {
    return null
  }
  const clear = () => {
    setFilters(DEFAULT_FILTERS)
    void navigate({ search: {} })
  }
  return <LinkedFilter onClear={clear}>{ruleLinkNote(rule, 'matches')}</LinkedFilter>
}

/** A banner when the last scan stopped with an error. The results so far stay below it. */
export function ScanError({ message, root }: { message: string; root: string }) {
  const start = useStartScan()
  return (
    <Card role="alert" className="flex flex-wrap items-center gap-3 p-4">
      <TriangleAlert aria-hidden="true" className="size-5 text-destructive" />
      <p className="min-w-0 flex-1">
        <span className="font-medium">The scan stopped.</span>{' '}
        <span className="text-muted-foreground">{message}</span>
      </p>
      <Button variant="outline" disabled={start.isPending} onClick={() => start.mutate(root)}>
        Scan again
      </Button>
    </Card>
  )
}

/** The list when it shows no rows: none found, or the filters hide them all. */
export function Empty({ filtered, onClear }: { filtered: boolean; onClear: () => void }) {
  if (!filtered) {
    return (
      <EmptyState icon={CircleCheck} title="Nothing to clean">
        The last scan found no build artifacts in this folder.
      </EmptyState>
    )
  }
  return (
    <EmptyState
      icon={ListFilter}
      title="Nothing matches these filters"
      action={
        <Button variant="outline" onClick={onClear}>
          Clear filters
        </Button>
      }
    >
      The safety, ecosystem, or size filters hide every item.
    </EmptyState>
  )
}

export function NoCurrent() {
  return (
    <Card role="region" aria-label="Selected item" className="p-4 text-muted-foreground">
      Select a row to see what it is and how it comes back.
    </Card>
  )
}
