import type { Worktree } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { formatBytes, sumSizes } from '@/lib/format'

import { worktreesQuery } from './queries'
import { useWorktreeActions } from './worktree-actions'
import { WorktreeDialog } from './WorktreeDialog'
import { WorktreeTable } from './WorktreeTable'

/**
 * The linked worktrees of the last scan, with the state and evidence of each one. Only a finished
 * worktree can be picked; one that is not done keeps its checkout, and the list above cleans its
 * build artifacts.
 */
export function Worktrees() {
  const rows = useQuery(worktreesQuery).data ?? []
  const [picked, setPicked] = useState<string[]>([])
  const [confirming, setConfirming] = useState<Worktree[]>([])
  const { check, remove } = useWorktreeActions((paths) =>
    setPicked((now) => now.filter((p) => !paths.includes(p))),
  )
  const finished = rows.filter((w) => w.cleanable)
  const chosen = finished.filter((w) => picked.includes(w.path))
  const toggle = (path: string, on: boolean) =>
    setPicked((now) => (on ? [...now, path] : now.filter((p) => p !== path)))

  return (
    <Card role="region" aria-labelledby="worktrees-title" className="grid gap-3 p-4">
      <div className="flex flex-wrap items-center gap-3">
        <h2 id="worktrees-title" className="min-w-0 flex-1 text-lg">
          {rows.length} linked worktrees, {formatBytes(sumSizes(rows))}; {finished.length} finished,{' '}
          {formatBytes(sumSizes(finished))}
        </h2>
        <Button variant="outline" disabled={check.isPending} onClick={() => check.mutate()}>
          {check.isPending ? 'Checking PRs' : 'Check PRs'}
        </Button>
        <Button disabled={chosen.length === 0} onClick={() => setConfirming(chosen)}>
          Remove {chosen.length} selected
        </Button>
      </div>
      {rows.length === 0 ? (
        <p className="text-muted-foreground">The last scan found no linked Git worktree.</p>
      ) : (
        <WorktreeTable rows={rows} picked={picked} onToggle={toggle} />
      )}
      <WorktreeDialog
        items={confirming}
        onClose={() => setConfirming([])}
        onRemove={(deleteBranch) =>
          remove.mutate({ paths: confirming.map((w) => w.path), deleteBranch })
        }
      />
    </Card>
  )
}
