import type { Candidate, CommandOutput, Method } from '@dclean/api'
import { Card } from '@dclean/ui/components/card'
import { useState } from 'react'

import { useClean, useExclude, useRunCommand } from '@/lib/clean-actions'
import { sumSizes } from '@/lib/format'

import { CandidateTable } from './CandidateTable'
import { Empty, NoCurrent } from './CleanupStates'
import { DeleteDialog } from './DeleteDialog'
import { Inspector } from './Inspector'
import { SelectionBar } from './SelectionBar'

function without(set: ReadonlySet<string>, paths: string[]): ReadonlySet<string> {
  const next = new Set(set)
  for (const path of paths) {
    next.delete(path)
  }
  return next
}

interface WorkspaceProps {
  candidates: Candidate[]
  rows: Candidate[]
  linked: string | null
  selected: ReadonlySet<string>
  onSelect: (change: (prev: ReadonlySet<string>) => ReadonlySet<string>) => void
  onClearFilters: () => void
}

/** The list, the inspector of the current row, the selection bar, and the delete confirmation. */
export function Workspace({
  candidates,
  rows,
  linked,
  selected,
  onSelect,
  onClearFilters,
}: WorkspaceProps) {
  const [current, setCurrent] = useState<string | null>(linked)
  const [deleting, setDeleting] = useState<Candidate[]>([])
  const [output, setOutput] = useState<CommandOutput | null>(null)
  const clean = useClean()
  const exclude = useExclude()
  const run = useRunCommand()

  const item = candidates.find((candidate) => candidate.path === current) ?? rows[0]
  const picked = candidates.filter((candidate) => selected.has(candidate.path))
  const busy = clean.isPending || exclude.isPending || run.isPending

  function cleanItems(items: Candidate[], method: Method) {
    clean.mutate(
      { paths: items.map((candidate) => candidate.path), method },
      {
        onSuccess: (results) => {
          const done = results.filter((result) => result.ok).map((result) => result.path)
          onSelect((prev) => without(prev, done))
        },
      },
    )
  }
  function toggle(paths: string[], on: boolean) {
    onSelect((prev) => (on ? new Set([...prev, ...paths]) : without(prev, paths)))
  }

  return (
    <>
      <div className="grid grid-cols-[minmax(0,1fr)_22rem] items-start gap-4 max-xl:grid-cols-1">
        <Card className="overflow-hidden p-0">
          {rows.length === 0 ? (
            <Empty filtered={candidates.length > 0} onClear={onClearFilters} />
          ) : (
            <CandidateTable
              rows={rows}
              largest={candidates[0]?.size ?? 1}
              selected={selected}
              current={item?.path ?? null}
              onToggle={(path, on) => toggle([path], on)}
              onToggleAll={(on) =>
                toggle(
                  rows.map((row) => row.path),
                  on,
                )
              }
              onCurrent={(path) => {
                setCurrent(path)
                setOutput(null)
              }}
            />
          )}
        </Card>
        {item === undefined ? (
          <NoCurrent />
        ) : (
          <Inspector
            candidate={item}
            output={output}
            busy={busy}
            onTrash={() => cleanItems([item], 'trash')}
            onRun={() => run.mutate(item.path, { onSuccess: setOutput })}
            onIgnore={() => exclude.mutate({ path: item.path, kind: 'ignore' })}
            onProtect={(project) => exclude.mutate({ path: project, kind: 'protect' })}
            onDelete={() => setDeleting([item])}
          />
        )}
      </div>
      {picked.length > 0 && (
        <SelectionBar
          count={picked.length}
          bytes={sumSizes(picked)}
          busy={busy}
          onClear={() => onSelect(() => new Set())}
          onDelete={() => setDeleting(picked)}
          onTrash={() => cleanItems(picked, 'trash')}
        />
      )}
      <DeleteDialog
        open={deleting.length > 0}
        count={deleting.length}
        bytes={sumSizes(deleting)}
        onClose={() => setDeleting([])}
        onTrash={() => cleanItems(deleting, 'trash')}
        onDelete={() => cleanItems(deleting, 'delete')}
      />
    </>
  )
}
