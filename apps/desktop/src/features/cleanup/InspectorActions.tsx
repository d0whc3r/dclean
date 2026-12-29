import { api, type Candidate } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { useMutation } from '@tanstack/react-query'
import { EyeOff, FolderOpen, FolderTree, Shield, SquareTerminal, Trash2 } from 'lucide-react'

import { useGitTrashCheck } from '@/components/git-trash-check'
import { JobDetails } from '@/components/JobStatus'
import { NewRuleFromFolder } from '@/features/rules/NewRuleFromFolder'
import { splitPath } from '@/lib/format'
import { usePathJob } from '@/lib/job-queries'

import { REPORT_ONLY, xcodeRefusal } from './grouping'

export interface InspectorActionsProps {
  candidate: Candidate
  busy: boolean
  onTrash: () => void
  onRun: () => void
  onIgnore: () => void
  onProtect: (project: string) => void
  onExplore: () => void
  onDelete: () => void
}

/**
 * The actions on the current item, and the state of its newest job. A job of the path refuses a
 * second one, so the actions wait while it runs.
 */
export function InspectorActions(props: InspectorActionsProps) {
  const { candidate } = props
  const project = candidate.project == null ? null : splitPath(candidate.project).name
  const { job, active } = usePathJob(candidate.path)
  const busy = props.busy || active
  const refusal = candidate.report_only ? REPORT_ONLY : xcodeRefusal(candidate)
  // Revealing only opens the file manager: it changes no selection and starts no job.
  const reveal = useMutation({ mutationFn: () => api.revealPath(candidate.path) })
  const git = useGitTrashCheck(candidate.path, props.onTrash)
  return (
    <>
      <div className="grid gap-2">
        <Button
          variant="default"
          className="w-full justify-start"
          disabled={busy || git.checking || refusal !== null}
          title={refusal ?? undefined}
          onClick={git.trash}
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
        <NewRuleFromFolder path={candidate.path} variant="ghost" className="w-full justify-start" />
        {candidate.project != null && (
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
        <Button variant="ghost" className="w-full justify-start" onClick={props.onExplore}>
          <FolderTree aria-hidden="true" />
          Open in Explorer
        </Button>
        <Button
          variant="ghost"
          className="w-full justify-start"
          disabled={reveal.isPending}
          onClick={() => reveal.mutate()}
        >
          <FolderOpen aria-hidden="true" />
          Show in folder
        </Button>
        {reveal.error !== null && (
          <p role="alert" className="text-sm text-destructive">
            {reveal.error.message}
          </p>
        )}
        <Button
          variant="destructive"
          className="w-full justify-start"
          disabled={busy || refusal !== null}
          title={refusal ?? undefined}
          onClick={props.onDelete}
        >
          Delete permanently
        </Button>
      </div>
      <div aria-live="polite">{job !== undefined && <JobDetails job={job} />}</div>
      {git.dialog}
    </>
  )
}
