import type { Job } from '@dclean/api'
import { buttonVariants } from '@dclean/ui/components/button'
import {
  Popover,
  PopoverContent,
  PopoverTitle,
  PopoverTrigger,
} from '@dclean/ui/components/popover'
import { ListChecks } from 'lucide-react'

import { JobDetails } from '@/components/JobStatus'
import { useJobs } from '@/lib/job-queries'
import { shortPath } from '@/lib/jobs'

/** What the jobs do now, for the live region: "2 running, 1 queued". */
function activity(jobs: Job[]): string {
  const running = jobs.filter((job) => job.state === 'running').length
  const queued = jobs.filter((job) => job.state === 'queued').length
  if (running + queued === 0) {
    return jobs.length > 0 ? 'No cleanup runs' : ''
  }
  return queued > 0 ? `${running} running, ${queued} queued` : `${running} running`
}

function JobItem({ job }: { job: Job }) {
  return (
    <li className="grid gap-1 border-b py-2 last:border-b-0">
      <span className="truncate measured text-foreground" title={job.path}>
        {shortPath(job.path)}
        <span className="text-muted-foreground"> {job.action}</span>
      </span>
      <JobDetails job={job} />
    </li>
  )
}

/** The Jobs button of the top bar and its panel: the jobs of this session, newest first, with Cancel. */
export function JobsPanel() {
  const jobs = useJobs()
  const now = activity(jobs)
  const active = jobs.filter((job) => job.state === 'running' || job.state === 'queued').length
  return (
    <>
      <span role="status" aria-live="polite" className="sr-only">
        {now}
      </span>
      <Popover>
        <PopoverTrigger
          className={buttonVariants({ variant: 'outline', size: 'sm' })}
          aria-label={now === '' ? 'Jobs' : `Jobs, ${now}`}
        >
          <ListChecks aria-hidden="true" />
          Jobs
          {active > 0 && <span className="measured">{active}</span>}
        </PopoverTrigger>
        <PopoverContent className="grid max-h-[70dvh] w-[28rem] gap-2 overflow-auto">
          <PopoverTitle>Cleanup jobs</PopoverTitle>
          <p className="text-xs text-muted-foreground">
            A folder in the Trash still takes its space. Empty the Trash to free it.
          </p>
          {jobs.length === 0 ? (
            <p className="text-muted-foreground">No cleanup ran in this session.</p>
          ) : (
            <ul aria-label="Jobs, newest first" className="m-0 list-none p-0">
              {jobs.toReversed().map((job) => (
                <JobItem key={job.id} job={job} />
              ))}
            </ul>
          )}
        </PopoverContent>
      </Popover>
    </>
  )
}
