import type { Candidate } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import type { Safety } from '@dclean/ui/patterns/safety'
import { AlertTriangle, EyeOff, Shield, SquareTerminal, Trash2 } from 'lucide-react'

import { formatBytes, formatCount, sumSizes } from '@/lib/format'

import { SafetySummary } from './CandidateCells'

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
  const safetyCounts: Record<Safety, number> = { safe: 0, caution: 0, dangerous: 0 }
  let withCommand = 0
  const projectSet = new Set<string>()
  for (const item of items) {
    safetyCounts[item.safety] += 1
    if (item.clean_cmd !== null) {
      withCommand += 1
    }
    if (item.project !== null) {
      projectSet.add(item.project)
    }
  }
  const projects = [...projectSet]
  const hasRisk = safetyCounts.caution > 0 || safetyCounts.dangerous > 0
  const mixedCommands = withCommand > 0 && withCommand < items.length

  return (
    <div className="sticky bottom-4 z-[200] flex flex-wrap items-center justify-between gap-3 rounded-xl border border-input bg-muted py-3 ps-4 pe-3">
      <div className="flex flex-wrap items-center gap-3">
        <p role="status" className="text-sm">
          <span className="measured">{formatCount(items.length)}</span> selected,{' '}
          <span className="measured">{formatBytes(sumSizes(items))}</span>
        </p>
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
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <Button variant="ghost" size="sm" onClick={onClear}>
          Clear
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
      </div>
    </div>
  )
}
