import type { Worktree } from '@dclean/api'
import { Checkbox } from '@dclean/ui/components/checkbox'

import { PathText } from '@/components/data'
import { formatBytes } from '@/lib/format'

/** The worktrees with their state and evidence; only a finished one has a checkbox to pick. */
export function WorktreeTable({
  rows,
  picked,
  onToggle,
}: {
  rows: readonly Worktree[]
  picked: readonly string[]
  onToggle: (path: string, on: boolean) => void
}) {
  return (
    <table className="w-full text-sm">
      <thead className="text-left text-muted-foreground">
        <tr>
          <th className="w-8">
            <span className="sr-only">Select</span>
          </th>
          <th>Worktree</th>
          <th>Branch</th>
          <th>State</th>
          <th>Evidence</th>
          <th className="text-right">Size</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((w) => (
          <tr key={w.path} className="border-t align-top">
            <td className="py-1.5">
              <Checkbox
                aria-label={`Select ${w.path}`}
                // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
                checked={picked.includes(w.path)}
                disabled={!w.cleanable}
                title={w.cleanable ? undefined : 'Only an integrated or merged worktree'}
                onCheckedChange={(on) => onToggle(w.path, on)}
              />
            </td>
            <td className="py-1.5">
              <PathText path={w.path} />
              <div className="text-xs text-muted-foreground">in {w.repo}</div>
            </td>
            <td className="py-1.5 font-mono">{w.branch ?? 'detached'}</td>
            <td className={w.cleanable ? 'py-1.5 text-success' : 'py-1.5'}>{w.label}</td>
            <td className="py-1.5 text-muted-foreground">{w.evidence}</td>
            <td className="py-1.5 text-right measured">{formatBytes(w.size)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  )
}
