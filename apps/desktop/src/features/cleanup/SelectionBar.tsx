import { api, type Candidate, type SelectionSize } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { type UseQueryResult, useQuery } from '@tanstack/react-query'
import { AlertTriangle, Bot, EyeOff, ListTree, Shield, SquareTerminal, Trash2 } from 'lucide-react'

import { SelectionDock } from '@/components/SelectionDock'
import { formatBytes, formatCount, sumSizes } from '@/lib/format'

import { SafetySummary } from './CandidateCells'
import { copySelection, projectsOf } from './clean-actions'
import { FreeSpaceAfter } from './FreeSpaceAfter'
import { SIZE_NOTE_TEXT, estimateNotes } from './size-notes'

export interface SelectionBarProps {
  /** The selected candidates; the bar shows their count, total size, safety summary, and bulk actions. */
  items: readonly Candidate[]
  busy: boolean
  onClear: () => void
  onDelete: () => void
  onTrash: () => void
  onRunCommands: () => void
  onPreferCommands: () => void
  onIgnore: () => void
  onProtect: (projects: string[]) => void
}

/** The reclaimable bytes of the selection, or why they are not there yet. */
function Reclaimable({ query }: { query: UseQueryResult<SelectionSize> }) {
  if (query.data !== undefined) {
    return (
      <>
        <span className="measured">
          {query.data.estimated ? '~' : ''}
          {formatBytes(query.data.reclaimable_bytes)}
        </span>{' '}
        reclaimable
      </>
    )
  }
  if (query.isError) {
    return <span title={query.error.message}>reclaimable not measured</span>
  }
  return <span className="text-muted-foreground">measuring…</span>
}

/** The count, disk usage, and reclaimable bytes of the selection, measured together. */
function SelectionSizes({ items }: { items: readonly Candidate[] }) {
  const paths = items.map((item) => item.path).toSorted()
  const query = useQuery({
    queryKey: ['measure-selection', paths],
    queryFn: () => api.measureSelection(paths),
  })
  const estimates = estimateNotes(query.data?.size_notes ?? [])
  const cloudOnly = query.data?.size_notes.includes('cloud_only') === true
  return (
    <>
      <p role="status" className="text-sm">
        <span className="measured">{formatCount(items.length)}</span> selected,{' '}
        <span className="measured">{formatBytes(query.data?.size ?? sumSizes(items))}</span> on
        disk, <Reclaimable query={query} />
      </p>
      {estimates.length > 0 && (
        <p role="note" aria-label="Estimate" className="text-xs text-muted-foreground">
          <span className="font-medium text-foreground">Estimate:</span>{' '}
          {estimates.map((note) => SIZE_NOTE_TEXT[note]).join(' ')}
        </p>
      )}
      {cloudOnly && (
        <p role="note" aria-label="Cloud only" className="text-xs text-muted-foreground">
          <span className="font-medium text-foreground">Cloud only:</span>{' '}
          {SIZE_NOTE_TEXT.cloud_only}
        </p>
      )}
      {query.data !== undefined && <FreeSpaceAfter free={query.data.free} />}
    </>
  )
}

/** The bar under the list while items are selected, with the actions for all of them. */
export function SelectionBar({
  items,
  busy,
  onClear,
  onDelete,
  onTrash,
  onRunCommands,
  onPreferCommands,
  onIgnore,
  onProtect,
}: SelectionBarProps) {
  const safetyCounts: Record<Candidate['safety'], number> = { safe: 0, caution: 0, dangerous: 0 }
  let withCommand = 0
  for (const item of items) {
    safetyCounts[item.safety] += 1
    if (item.clean_cmd !== null) {
      withCommand += 1
    }
  }
  const projects = projectsOf(items)
  const hasRisk = safetyCounts.caution > 0 || safetyCounts.dangerous > 0
  const mixedCommands = withCommand > 0 && withCommand < items.length

  return (
    <SelectionDock
      onClear={onClear}
      status={
        <>
          <SelectionSizes items={items} />
          {hasRisk && (
            <div
              role="note"
              aria-label="Safety warning"
              className="inline-flex items-center gap-1.5 rounded-md border border-destructive/30 bg-destructive/10 px-2 py-0.5 text-xs"
            >
              <AlertTriangle aria-hidden="true" className="size-3.5 shrink-0 text-destructive" />
              <SafetySummary counts={safetyCounts} />
            </div>
          )}
        </>
      }
    >
      <Button
        variant="ghost"
        size="sm"
        title="Copy a prompt that asks a coding agent to check each folder for Git work first"
        onClick={() => void copySelection(items, 'prompt')}
      >
        <Bot aria-hidden="true" />
        Copy prompt
      </Button>
      <Button variant="ghost" size="sm" onClick={() => void copySelection(items, 'paths')}>
        <ListTree aria-hidden="true" />
        Copy paths
      </Button>
      <Button variant="ghost" size="sm" disabled={busy} onClick={onIgnore}>
        <EyeOff aria-hidden="true" />
        Ignore
      </Button>
      {projects.length > 0 && (
        <Button variant="ghost" size="sm" disabled={busy} onClick={() => onProtect(projects)}>
          <Shield aria-hidden="true" />
          {projects.length === 1
            ? 'Protect project'
            : `Protect ${formatCount(projects.length)} projects`}
        </Button>
      )}
      {withCommand > 0 && (
        <Button variant="outline" size="sm" disabled={busy} onClick={onRunCommands}>
          <SquareTerminal aria-hidden="true" />
          {mixedCommands ? `Run commands (${formatCount(withCommand)})` : 'Run clean commands'}
        </Button>
      )}
      {mixedCommands && (
        <Button variant="outline" size="sm" disabled={busy} onClick={onPreferCommands}>
          <SquareTerminal aria-hidden="true" />
          Prefer commands
        </Button>
      )}
      <Button variant="destructive" size="sm" disabled={busy} onClick={onDelete}>
        Delete permanently
      </Button>
      <Button variant="default" size="sm" disabled={busy} onClick={onTrash}>
        <Trash2 aria-hidden="true" />
        Move to Trash
      </Button>
    </SelectionDock>
  )
}
