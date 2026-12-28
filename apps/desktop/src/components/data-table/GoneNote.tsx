import type { ExclusionEntry } from '@dclean/api'
import { useQuery } from '@tanstack/react-query'
import type { ReactNode } from 'react'

import { JobState } from '@/components/JobStatus'
import { exclusionsQuery, KIND_LABEL } from '@/features/protected/exclusions'
import { useJobsByPath } from '@/lib/job-queries'

/** The classes of the cells of a gone row. */
export const GONE_CELL = 'opacity-45'

/**
 * What happened to a row that left the data, over the end of the row, so the row keeps its height.
 * The cells under it are `inert`: a click, a key, or a screen reader reaches this note only.
 */
export function GoneNote({ children }: { children: ReactNode }) {
  return (
    <span className="absolute inset-y-0 end-3 z-10 my-auto flex h-fit max-w-1/2 items-center rounded-md border bg-card px-2 py-0.5 text-xs text-muted-foreground">
      {children}
    </span>
  )
}

function covers(entry: ExclusionEntry, path: string): boolean {
  return entry.path === path || (entry.recursive && path.startsWith(`${entry.path}/`))
}

/** The note of a gone row of `path`: its finished job, or else the exclusion that covers it. */
export function GonePath({ path }: { path: string }) {
  const job = useJobsByPath().get(path)
  const exclusion = useQuery(exclusionsQuery).data?.entries.find((entry) => covers(entry, path))
  return (
    <GoneNote>
      {job?.state === 'done' ? (
        <JobState job={job} />
      ) : (
        ((exclusion && KIND_LABEL[exclusion.kind]) ?? 'No longer in this list')
      )}
    </GoneNote>
  )
}
