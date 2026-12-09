import type { DuplicateGroup, Duplicates } from '@dclean/api'
import { Badge } from '@dclean/ui/components/badge'
import { Checkbox } from '@dclean/ui/components/checkbox'
import { Copy } from 'lucide-react'

import { EmptyState, PathText } from '@/components/data'
import { JobState } from '@/components/JobStatus'
import { formatBytes, formatCount } from '@/lib/format'
import { useJobsByPath } from '@/lib/job-queries'

import { CATEGORY_LABEL, categoryOf, reclaimable, type Section } from './grouping'
import { canSelect, type Selection } from './selection'

interface Pick {
  found: Duplicates
  selection: Selection
  onToggle: (path: string) => void
}

function Group({ group, found, selection, onToggle }: Pick & { group: DuplicateGroup }) {
  const jobs = useJobsByPath()
  return (
    <li className="grid gap-2 border-b py-3 last:border-b-0">
      <p className="text-sm">
        <span className="measured font-medium">{formatBytes(reclaimable(group))}</span> to reclaim:{' '}
        <span className="measured">{formatBytes(group.len)}</span> ×{' '}
        <span className="measured">{group.files.length}</span> copies{' '}
        <span className="text-xs text-muted-foreground">
          {CATEGORY_LABEL[categoryOf(group)]},{' '}
          <span className="measured">sha256 {group.hash.slice(0, 12)}</span>
        </span>
      </p>
      <ul className="grid gap-1">
        {group.files.map(({ path, reference }) => {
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
              {reference && (
                <Badge variant="secondary" title="A copy in a reference folder never moves">
                  Reference
                </Badge>
              )}
              {job !== undefined && <JobState job={job} />}
            </li>
          )
        })}
      </ul>
    </li>
  )
}

/** The groups of each section under a heading with its reclaimable bytes first; no heading without a label. */
export function GroupList({ sections, ...pick }: Pick & { sections: Section[] }) {
  return sections.map((section) => (
    <section key={section.label} aria-label={section.label || undefined}>
      {section.label !== '' && (
        <h3 className="border-b pt-3 pb-1 text-sm font-medium">
          <span className="measured">{formatBytes(section.reclaimable)}</span> {section.label},{' '}
          <span className="measured">{formatCount(section.count)}</span>{' '}
          {section.count === 1 ? 'group' : 'groups'}
        </h3>
      )}
      <ul>
        {section.groups.map((group) => (
          <Group key={group.hash} group={group} {...pick} />
        ))}
      </ul>
    </section>
  ))
}

/** The search of duplicates found no two files with the same content. */
export function NoDuplicates({ roots }: { roots: string[] }) {
  return (
    <EmptyState icon={Copy} title="No duplicate files">
      None under <span className="measured text-foreground/80">{roots.join(', ')}</span>. Lower the
      smallest file size to read more files.
    </EmptyState>
  )
}
