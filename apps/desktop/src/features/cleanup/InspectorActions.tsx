import type { Candidate } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { EyeOff, Shield, SquareTerminal, Trash2 } from 'lucide-react'

import { JobDetails } from '@/components/JobStatus'
import { splitPath } from '@/lib/format'
import { usePathJob } from '@/lib/job-queries'

export interface InspectorActionsProps {
  candidate: Candidate
  busy: boolean
  onTrash: () => void
  onRun: () => void
  onIgnore: () => void
  onProtect: (project: string) => void
  onDelete: () => void
}

/**
 * The actions on the current item, and the state of its newest job. A job of the path refuses a
 * second one, so the actions wait while it runs.
 */
export function InspectorActions(props: InspectorActionsProps) {
  const { candidate } = props
  const project = candidate.project === null ? null : splitPath(candidate.project).name
  const { job, active } = usePathJob(candidate.path)
  const busy = props.busy || active
  return (
    <>
      <div className="grid gap-2">
        <Button
          variant="default"
          className="w-full justify-start"
          disabled={busy}
          onClick={props.onTrash}
        >
          <Trash2 aria-hidden="true" />
          Move to Trash
        </Button>
        {candidate.clean_cmd !== null && (
          <Button
            variant="outline"
            className="w-full justify-start"
            disabled={busy}
            onClick={props.onRun}
          >
            <SquareTerminal aria-hidden="true" />
            Run {candidate.clean_cmd}
          </Button>
        )}
        <Button
          variant="ghost"
          className="w-full justify-start"
          disabled={busy}
          onClick={props.onIgnore}
        >
          <EyeOff aria-hidden="true" />
          Ignore this folder
        </Button>
        {candidate.project !== null && (
          <Button
            variant="ghost"
            className="w-full justify-start"
            disabled={busy}
            onClick={() => props.onProtect(candidate.project ?? '')}
          >
            <Shield aria-hidden="true" />
            Protect {project}
          </Button>
        )}
        <Button
          variant="destructive"
          className="w-full justify-start"
          disabled={busy}
          onClick={props.onDelete}
        >
          Delete permanently
        </Button>
      </div>
      <div aria-live="polite">{job !== undefined && <JobDetails job={job} />}</div>
    </>
  )
}
