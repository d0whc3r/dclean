import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'

import { NoScan, SectionPending } from '@/features/shell/NoScan'
import { formatBytes, sumSizes } from '@/lib/format'
import { cachesQuery, candidatesQuery, diskQuery, stateQuery, throwWhenEmpty } from '@/lib/queries'

import { EcosystemPanel } from './EcosystemPanel'
import { LargestPanel } from './LargestPanel'
import { bySafety, diskParts } from './parts'
import { StackPanel } from './StackPanel'
import { Summary } from './Summary'

/** The first section: what the user can get back, the disk, and where the space is. */
export function Overview() {
  const state = useQuery(stateQuery).data
  const candidates = useQuery({ ...candidatesQuery, throwOnError: throwWhenEmpty }).data
  const caches = useQuery({ ...cachesQuery, throwOnError: throwWhenEmpty }).data
  const disk = useQuery({ ...diskQuery, throwOnError: throwWhenEmpty }).data

  if (state?.summary == null) {
    return <NoScan />
  }
  if (candidates === undefined || caches === undefined) {
    return <SectionPending label="Measuring the results of the last scan" />
  }
  const artifactBytes = sumSizes(candidates)
  const cacheBytes = sumSizes(caches)

  return (
    <div className="grid grid-cols-[minmax(0,1.25fr)_minmax(0,1fr)_minmax(0,1fr)] gap-4 max-xl:grid-cols-2 max-md:grid-cols-1">
      <Summary artifactBytes={artifactBytes} cacheBytes={cacheBytes} folders={candidates.length} />
      <StackPanel
        title="Disk"
        withShare
        aside={
          disk !== undefined && (
            <span className="text-muted-foreground">
              <span className="measured">{disk.mount}</span>,{' '}
              <span className="measured">{formatBytes(disk.total_bytes)}</span>
            </span>
          )
        }
        parts={disk === undefined ? [] : diskParts(disk, artifactBytes, cacheBytes)}
      />
      <StackPanel
        title="By safety"
        aside={
          <Link
            to="/rules"
            className="text-foreground/80 underline decoration-input hover:text-primary"
          >
            What the levels mean
          </Link>
        }
        parts={bySafety([...candidates, ...caches])}
      />
      <EcosystemPanel candidates={candidates} caches={caches} />
      <LargestPanel candidates={candidates} caches={caches} />
    </div>
  )
}
