import type { Duplicates } from '@dclean/api'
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
import { Button } from '@dclean/ui/components/button'
import { Trash2 } from 'lucide-react'
import { useState, type ReactNode } from 'react'

import { FilterBar } from '@/components/filters/FilterBar'
import { formatBytes, formatCount } from '@/lib/format'
import { useJobsByPath, useStartJobs } from '@/lib/job-queries'

import { canRemove, selectedBytes, withReference, type Selection } from './selection'

/** The search by path, the filters, the selected copies, Move to Trash, and its confirmation. Each copy becomes a job. */
export function DuplicateActions({
  found,
  selection,
  onSelect,
  onStarted,
  query,
  onQuery,
  shown,
  filters,
  filtered,
  onClearAll,
}: {
  found: Duplicates
  selection: Selection
  onSelect: (selection: Selection) => void
  onStarted: () => void
  query: string
  onQuery: (query: string) => void
  /** The number of groups that the search and the filters show. */
  shown: number
  /** The filters and the grouping, after the search. */
  filters: ReactNode
  /** Whether a filter of `filters` differs from its default. */
  filtered: boolean
  onClearAll: () => void
}) {
  const [confirming, setConfirming] = useState(false)
  const start = useStartJobs()
  const bytes = formatBytes(selectedBytes(found, selection))
  const allowed = canRemove(found, selection)
  const referenced = withReference(found, useJobsByPath())
  return (
    <>
      <FilterBar
        label="Filter by path"
        query={query}
        onQuery={onQuery}
        shown={shown}
        active={filtered}
        onClearAll={onClearAll}
        actions={
          <>
            <p role="status">
              <span className="measured">{formatCount(selection.size)}</span> selected,{' '}
              <span className="measured">{bytes}</span>
              {!allowed && selection.size > 0 && ': keep at least one copy of each group'}
            </p>
            {found.references.length > 0 && (
              <Button
                variant="outline"
                disabled={referenced.size === 0}
                title={
                  referenced.size === 0
                    ? 'No group holds a reference copy and another copy'
                    : undefined
                }
                onClick={() => onSelect(referenced)}
              >
                Select copies with a reference
              </Button>
            )}
            <Button disabled={!allowed || start.isPending} onClick={() => setConfirming(true)}>
              <Trash2 aria-hidden="true" />
              Move to Trash
            </Button>
          </>
        }
      >
        {filters}
      </FilterBar>
      <AlertDialog open={confirming} onOpenChange={setConfirming}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Move the selected copies to the Trash?</AlertDialogTitle>
            <AlertDialogDescription>
              dclean moves <span className="measured">{formatCount(selection.size)}</span>{' '}
              {selection.size === 1 ? 'file' : 'files'}, <span className="measured">{bytes}</span>,
              to the Trash, and keeps the other copies. The same content is not always redundant:
              check that each file can go. The space comes back when you empty the Trash.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                start.mutate([...selection].map((path) => ({ path, action: 'duplicate' })))
                onStarted()
                setConfirming(false)
              }}
            >
              Move to Trash
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}
