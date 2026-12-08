import { Link } from '@tanstack/react-router'

import { NoScan, SectionPending } from '@/features/shell/NoScan'
import { formatBytes, sumSizes } from '@/lib/format'
import { sessionJobTotals } from '@/lib/jobs'

import { EcosystemPanel } from './EcosystemPanel'
import { LargestPanel } from './LargestPanel'
import { bySafety, diskParts } from './parts'
import { useOverview } from './queries'
import { StackPanel } from './StackPanel'
import { IncompleteScan, Summary } from './Summary'

/** The first section: what the user can get back, the disk, and where the space is. */
export function Overview() {
  const { state, candidates, caches, disk, trash, jobs } = useOverview()

  if (state?.summary == null) {
    return <NoScan />
  }
  if (candidates === undefined || caches === undefined) {
    return <SectionPending label="Measuring the results of the last scan" />
  }
  const artifactBytes = sumSizes(candidates)
  const cacheBytes = sumSizes(caches)
  const { activeJobs, reclaimingBytes, freedBytes, trashedBytes } = sessionJobTotals(
    jobs,
    candidates,
    caches,
  )

  return (
    <div className="grid grid-cols-[minmax(0,1.25fr)_minmax(0,1fr)_minmax(0,1fr)] gap-4 max-xl:grid-cols-2 max-md:grid-cols-1">
      <IncompleteScan summary={state.summary} />
      <Summary
        artifactBytes={artifactBytes}
        cacheBytes={cacheBytes}
        folders={candidates.length}
        activeJobs={activeJobs}
        reclaimingBytes={reclaimingBytes}
        freedBytes={freedBytes}
        trashedBytes={trashedBytes}
        trash={trash}
      />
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
        parts={
          disk === undefined ? [] : diskParts(disk, artifactBytes, cacheBytes, trash?.bytes ?? 0)
        }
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
