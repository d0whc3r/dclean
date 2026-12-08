import { api, type Candidate } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@dclean/ui/components/tooltip'
import { SafetyBadge } from '@dclean/ui/patterns/safety'
import { useMutation } from '@tanstack/react-query'
import { BookOpen, Copy } from 'lucide-react'
import type { ReactNode } from 'react'
import { toast } from 'sonner'

import { formatBytes, splitPath } from '@/lib/format'

import { SIZE_NOTE_TEXT } from './size-notes'

function Fact({ term, children }: { term: string; children: ReactNode }) {
  return (
    <div className="grid gap-0.5">
      <dt className="text-xs text-muted-foreground">{term}</dt>
      <dd className="m-0 text-foreground/80">{children}</dd>
    </div>
  )
}

function CleanCommand({ command }: { command: string }) {
  async function copy() {
    try {
      await navigator.clipboard.writeText(command)
      toast('Copied the command.')
    } catch {
      toast('The clipboard is not available.')
    }
  }
  return (
    <span className="flex items-center justify-between gap-2 rounded-lg border bg-muted py-1 ps-3 pe-1 font-mono text-info">
      {command}
      <Tooltip>
        <TooltipTrigger
          render={<Button variant="ghost" size="icon-sm" aria-label="Copy command" />}
          onClick={() => void copy()}
        >
          <Copy aria-hidden="true" />
        </TooltipTrigger>
        <TooltipContent>Copy command</TooltipContent>
      </Tooltip>
    </span>
  )
}

/** Opens the official page of the clean command of `ruleId` in the browser. */
export function CommandDocs({ ruleId }: { ruleId: string }) {
  const open = useMutation({ mutationFn: () => api.openRuleDocs(ruleId) })
  return (
    <>
      <Button
        variant="ghost"
        size="sm"
        className="justify-self-start"
        disabled={open.isPending}
        onClick={() => open.mutate()}
      >
        <BookOpen aria-hidden="true" />
        Documentation of the command
      </Button>
      {open.error !== null && (
        <p role="alert" className="text-sm text-destructive">
          {open.error.message}
        </p>
      )}
    </>
  )
}

/** What the inspected item is, how safe it is, how it comes back, and its clean command. */
export function InspectorFacts({ candidate }: { candidate: Candidate }) {
  const project = candidate.project === null ? null : splitPath(candidate.project).name
  const cloudOnly = candidate.size === 0 && candidate.size_notes.includes('cloud_only')

  return (
    <dl className="m-0 grid gap-3">
      <Fact term="What it is">
        {candidate.rule_name} folder
        {project !== null && (
          <>
            {' '}
            of the project <span className="measured">{project}</span>
          </>
        )}
        .
      </Fact>
      <Fact term="Disk">
        {cloudOnly ? (
          'Cloud only: takes no local space'
        ) : (
          <span className="measured">{formatBytes(candidate.size)}</span>
        )}
      </Fact>
      <Fact term="Logical">
        <span className="measured">{formatBytes(candidate.logical_bytes)}</span>
      </Fact>
      <Fact term="Reclaimable">
        <span className="measured">
          {candidate.estimated ? '~' : ''}
          {formatBytes(candidate.reclaimable_bytes)}
        </span>
        {candidate.estimated && ' (estimate)'}
      </Fact>
      {candidate.size_notes.length > 0 && (
        <Fact term="Why the sizes differ">
          <ul className="m-0 grid gap-1 ps-4">
            {candidate.size_notes.map((note) => (
              <li key={note}>{SIZE_NOTE_TEXT[note]}</li>
            ))}
          </ul>
        </Fact>
      )}
      <Fact term="Safety">
        <SafetyBadge safety={candidate.safety} />
      </Fact>
      <Fact term="How it comes back">{candidate.restore}</Fact>
      {candidate.clean_cmd !== null && (
        <Fact term="Official clean command">
          <span className="grid gap-1">
            <CleanCommand command={candidate.clean_cmd} />
            {candidate.docs_url !== null && <CommandDocs ruleId={candidate.rule_id} />}
          </span>
        </Fact>
      )}
    </dl>
  )
}
