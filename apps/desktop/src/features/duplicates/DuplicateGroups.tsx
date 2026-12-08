import type { DuplicateGroup, Duplicates } from '@dclean/api'
import { Card } from '@dclean/ui/components/card'
import { Checkbox } from '@dclean/ui/components/checkbox'
import { useState } from 'react'

import { PathText } from '@/components/data'
import { JobState } from '@/components/JobStatus'
import { formatBytes, formatCount } from '@/lib/format'
import { useJobsByPath } from '@/lib/job-queries'

import { DuplicateActions } from './DuplicateActions'
import { canSelect, defaultSelection, toggle, type Selection } from './selection'

function Group({
  group,
  found,
  selection,
  onToggle,
}: {
  group: DuplicateGroup
  found: Duplicates
  selection: Selection
  onToggle: (path: string) => void
}) {
  const jobs = useJobsByPath()
  return (
    <li className="grid gap-2 border-b py-3 last:border-b-0">
      <p className="text-sm">
        <span className="measured">{formatBytes(group.len)}</span> ×{' '}
        <span className="measured">{group.files.length}</span> copies{' '}
        <span className="measured text-xs text-muted-foreground">
          sha256 {group.hash.slice(0, 12)}
        </span>
      </p>
      <ul className="grid gap-1">
        {group.files.map(({ path }) => {
          const job = jobs.get(path)
          return (
            <li key={path} className="flex items-center gap-3 text-sm">
              <Checkbox
                aria-label={`Select ${path}`}
                // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
                checked={selection.has(path)}
                disabled={!canSelect(found, path) || job !== undefined}
                onCheckedChange={() => onToggle(path)}
              />
              <PathText path={path} className="min-w-0 flex-1" />
              {job !== undefined && <JobState job={job} />}
            </li>
          )
        })}
      </ul>
    </li>
  )
}

/** The groups of duplicate files, a search by path, a selection of the copies to move, and Move to Trash. */
export function DuplicateGroups({ found }: { found: Duplicates }) {
  const [selection, setSelection] = useState(defaultSelection)
  const [query, setQuery] = useState('')
  if (found.groups.length === 0) {
    return (
      <Card className="p-4 text-sm text-muted-foreground">
        No duplicate files under {found.roots.join(', ')}. Lower the smallest file size to read more
        files.
      </Card>
    )
  }
  const q = query.trim().toLowerCase()
  const shown = found.groups.filter((group) =>
    group.files.some(({ path }) => path.toLowerCase().includes(q)),
  )
  return (
    <Card role="region" aria-label="Duplicate groups" className="grid gap-2 p-4">
      <DuplicateActions
        found={found}
        selection={selection}
        onStarted={() => setSelection(defaultSelection())}
        query={query}
        onQuery={setQuery}
        shown={shown.length}
      />
      {shown.length === 0 && (
        <p className="text-sm text-muted-foreground">No duplicate group matches the search.</p>
      )}
      <ul>
        {shown.slice(0, 200).map((group) => (
          <Group
            key={group.hash}
            group={group}
            found={found}
            selection={selection}
            onToggle={(path) => setSelection((current) => toggle(current, path))}
          />
        ))}
      </ul>
      {(found.errors > 0 || found.changed > 0) && (
        <p className="text-xs text-muted-foreground">
          {formatCount(found.errors)} entries could not be read, and {formatCount(found.changed)}{' '}
          files changed while dclean read them. They are in no group.
        </p>
      )}
    </Card>
  )
}

/** The hard links: paths that share one copy on disk. They free nothing, so none can be picked. */
export function HardLinks({ found }: { found: Duplicates }) {
  if (found.hard_links.length === 0) {
    return null
  }
  return (
    <Card role="region" aria-labelledby="hard-links-h" className="grid gap-2 p-4">
      <h2 id="hard-links-h" className="text-lg">
        Hard links (no space to reclaim)
      </h2>
      <ul>
        {found.hard_links.map((set) => (
          <li key={set.paths[0]} className="grid gap-1 border-b py-2 text-sm last:border-b-0">
            <span className="measured">{formatBytes(set.len)}</span>
            {set.paths.map((path) => (
              <PathText key={path} path={path} />
            ))}
          </li>
        ))}
      </ul>
    </Card>
  )
}
