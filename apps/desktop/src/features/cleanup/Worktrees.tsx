import { Button } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { useQuery } from '@tanstack/react-query'
import { useState, type ComponentProps } from 'react'

import { formatBytes, sumSizes } from '@/lib/format'
import { useKeepKey } from '@/lib/scan-events'

import { worktreesQuery } from './queries'
import { useWorktreeActions } from './worktree-actions'
import { WorktreeSelection } from './WorktreeDialog'
import { WorktreeTable } from './WorktreeTable'

const NO_ROWS: never[] = []

/**
 * The linked worktrees of the last scan, with the state and evidence of each one. Only a finished
 * worktree can be picked; one that is not done keeps its checkout, and the list above cleans its
 * build artifacts.
 */
export function Worktrees() {
  const query = useQuery(worktreesQuery)
  const rows = query.data ?? NO_ROWS
  const read = useKeepKey(query)
  const [selection, setSelection] = useState<ComponentProps<typeof WorktreeTable>['selection']>({})
  const { check, remove, explore } = useWorktreeActions((paths) =>
    setSelection((now) =>
      Object.fromEntries(Object.entries(now).filter(([p]) => !paths.includes(p))),
    ),
  )
  const finished = rows.filter((w) => w.cleanable)
  const chosen = finished.filter((w) => selection[w.path])

  // The selection bar sits beside the card, not in it, like the bar of the build artifacts.
  return (
    <div className="grid gap-4">
      <Card
        role="region"
        aria-labelledby="worktrees-title"
        className="grid grid-cols-[minmax(0,1fr)] gap-3 p-4"
      >
        <div className="flex flex-wrap items-center gap-3">
          <h2 id="worktrees-title" className="min-w-0 flex-1 text-lg">
            {rows.length} linked worktrees use{' '}
            <span className="measured">{formatBytes(sumSizes(rows))}</span>.{' '}
            <span className="text-muted-foreground">
              {finished.length} finished can go:{' '}
              <span className="measured text-success">{formatBytes(sumSizes(finished))}</span>
            </span>
          </h2>
          <Button variant="outline" disabled={check.isPending} onClick={() => check.mutate()}>
            {check.isPending ? 'Checking PRs' : 'Check PRs'}
          </Button>
        </div>
        <WorktreeTable
          rows={rows}
          // Check PRs shows each worktree in the place of its new state.
          keepKey={check.isPending ? null : read}
          selection={selection}
          onSelection={setSelection}
          onExplore={explore}
        />
      </Card>
      <WorktreeSelection
        chosen={chosen}
        onClear={() => setSelection({})}
        onRemove={(paths, deleteBranch) => remove.mutate({ paths, deleteBranch })}
      />
    </div>
  )
}
