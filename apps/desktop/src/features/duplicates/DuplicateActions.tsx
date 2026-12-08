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
import { useState } from 'react'

import { FilterBar } from '@/components/filters/FilterBar'
import { formatBytes, formatCount } from '@/lib/format'
import { useStartJobs } from '@/lib/job-queries'

import { canRemove, selectedBytes, type Selection } from './selection'

/** The search by path, the selected copies, Move to Trash, and its confirmation. Each copy becomes a job. */
export function DuplicateActions({
  found,
  selection,
  onStarted,
  query,
  onQuery,
  shown,
}: {
  found: Duplicates
  selection: Selection
  onStarted: () => void
  query: string
  onQuery: (query: string) => void
  /** The number of groups that the search shows. */
  shown: number
}) {
  const [confirming, setConfirming] = useState(false)
  const start = useStartJobs()
  const bytes = formatBytes(selectedBytes(found, selection))
  const allowed = canRemove(found, selection)
  return (
    <>
      <FilterBar
        label="Filter by path"
        query={query}
        onQuery={onQuery}
        shown={shown}
        actions={
          <>
            <p role="status">
              <span className="measured">{formatCount(selection.size)}</span> selected,{' '}
              <span className="measured">{bytes}</span>
              {!allowed && selection.size > 0 && ': keep at least one copy of each group'}
            </p>
            <Button disabled={!allowed || start.isPending} onClick={() => setConfirming(true)}>
              <Trash2 aria-hidden="true" />
              Move to Trash
            </Button>
          </>
        }
      />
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
