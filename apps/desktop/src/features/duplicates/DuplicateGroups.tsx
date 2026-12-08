import type { Duplicates } from '@dclean/api'
import { Card } from '@dclean/ui/components/card'
import { useState } from 'react'

import { PathText } from '@/components/data'
import { Choice, FilterSelect } from '@/components/filters/FilterSelect'
import { formatBytes, formatCount } from '@/lib/format'

import { DuplicateActions } from './DuplicateActions'
import {
  CATEGORY_LABEL,
  GROUP_BY_OPTIONS,
  categoryOf,
  sections,
  type Category,
  type GroupBy,
} from './grouping'
import { GroupList } from './GroupList'
import { defaultSelection, toggle } from './selection'

const SHOWN = 200

const CATEGORY_OPTIONS: readonly { value: Category | 'all'; label: string }[] = [
  { value: 'all', label: 'All categories' },
  ...Object.entries(CATEGORY_LABEL).map(([value, label]) => ({
    // The keys of CATEGORY_LABEL are categories.
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion
    value: value as Category,
    label,
  })),
]

/**
 * The groups of duplicate files, a search by path, a category filter, a grouping, a selection of
 * the copies to move, and Move to Trash.
 */
export function DuplicateGroups({ found }: { found: Duplicates }) {
  const [selection, setSelection] = useState(defaultSelection)
  const [query, setQuery] = useState('')
  const [category, setCategory] = useState<Category | 'all'>('all')
  const [groupBy, setGroupBy] = useState<GroupBy>('none')
  // The age of a copy counts from the end of the search, which remounts this view.
  const [nowSecs] = useState(() => Date.now() / 1000)
  if (found.groups.length === 0) {
    return (
      <Card className="p-4 text-sm text-muted-foreground">
        No duplicate files under {found.roots.join(', ')}. Lower the smallest file size to read more
        files.
      </Card>
    )
  }
  const q = query.trim().toLowerCase()
  const shown = found.groups.filter(
    (group) =>
      (category === 'all' || categoryOf(group) === category) &&
      group.files.some(({ path }) => path.toLowerCase().includes(q)),
  )
  return (
    <Card role="region" aria-label="Duplicate groups" className="grid gap-2 p-4">
      <DuplicateActions
        found={found}
        selection={selection}
        onSelect={setSelection}
        onStarted={() => setSelection(defaultSelection())}
        query={query}
        onQuery={setQuery}
        shown={shown.length}
        filtered={category !== 'all'}
        onClearAll={() => setCategory('all')}
        filters={
          <>
            <FilterSelect
              label="Category"
              value={category}
              options={CATEGORY_OPTIONS}
              onChange={setCategory}
              clearValue="all"
            />
            <Choice
              label="Group by"
              value={groupBy}
              options={GROUP_BY_OPTIONS}
              onChange={setGroupBy}
            />
          </>
        }
      />
      {shown.length === 0 && (
        <p className="text-sm text-muted-foreground">No duplicate group matches the filters.</p>
      )}
      {shown.length > SHOWN && (
        <p className="text-sm text-muted-foreground">
          The <span className="measured">{SHOWN}</span> groups with the most bytes to reclaim, of{' '}
          <span className="measured">{formatCount(shown.length)}</span>.
        </p>
      )}
      <GroupList
        sections={sections(shown, groupBy, nowSecs, SHOWN)}
        found={found}
        selection={selection}
        onToggle={(path) => setSelection((current) => toggle(current, path))}
      />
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
