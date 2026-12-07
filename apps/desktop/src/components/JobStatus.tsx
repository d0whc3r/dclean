import type { Job } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { cn } from '@dclean/ui/lib/utils'
import { Ban, Check, LoaderCircle, X } from 'lucide-react'

import { CommandConsole } from '@/components/CommandConsole'
import { useCancelJob, useJobsByPath } from '@/lib/job-queries'
import { canCancel, rowJob, type RowJobTone } from '@/lib/jobs'

const TONE: Record<RowJobTone, string> = {
  busy: 'text-info',
  done: 'text-success',
  failed: 'text-destructive',
  muted: 'text-muted-foreground',
}

const ICON = { busy: LoaderCircle, done: Check, failed: X, muted: Ban }

export function CancelJob({ job }: { job: Job }) {
  const cancel = useCancelJob()
  if (!canCancel(job)) {
    return null
  }
  return (
    <Button
      variant="ghost"
      size="sm"
      disabled={cancel.isPending}
      aria-label={`Cancel the job of ${job.path}`}
      onClick={() => cancel.mutate(job.id)}
    >
      Cancel
    </Button>
  )
}

/** The state of a job: an icon (a spinner while it waits or runs), a label, and the error. */
export function JobState({ job }: { job: Job }) {
  const decoration = rowJob(job)
  if (decoration === null) {
    return null
  }
  const Icon = ICON[decoration.tone]
  return (
    <span
      className={cn('flex min-w-0 items-center gap-1 text-xs', TONE[decoration.tone])}
      title={decoration.detail ?? undefined}
    >
      <Icon
        aria-hidden="true"
        className={cn('size-3 shrink-0', decoration.tone === 'busy' && 'motion-safe:animate-spin')}
      />
      <span className="truncate">
        {decoration.label}
        {decoration.detail !== null && `: ${decoration.detail}`}
      </span>
    </span>
  )
}

/** The cell of a table row: the state of the newest job of its path, and Cancel when it can stop. */
export function RowJobCell({ path }: { path: string }) {
  const job = useJobsByPath().get(path)
  if (job === undefined) {
    return null
  }
  return (
    <span className="flex min-w-0 items-center gap-1">
      <JobState job={job} />
      <CancelJob job={job} />
    </span>
  )
}

/** The newest job of an item: its state, Cancel, and the output of a clean command. */
export function JobDetails({ job }: { job: Job }) {
  return (
    <div className="grid gap-2">
      <span className="flex min-w-0 items-center justify-between gap-2">
        <JobState job={job} />
        <CancelJob job={job} />
      </span>
      {job.output.length > 0 && <CommandConsole job={job} />}
    </div>
  )
}
