import type { Candidate, CommandOutput } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { EyeOff, Shield, SquareTerminal, Trash2 } from 'lucide-react'

import { CommandConsole } from '@/components/CommandConsole'
import { Swatch } from '@/components/data'
import { Boundary } from '@/components/Failure'
import { ecoColor } from '@/lib/ecosystems'
import { formatBytes, splitPath } from '@/lib/format'

import { InspectorFacts } from './InspectorFacts'

interface InspectorProps {
  candidate: Candidate
  output: CommandOutput | null
  busy: boolean
  onTrash: () => void
  onRun: () => void
  onIgnore: () => void
  onProtect: (project: string) => void
  onDelete: () => void
}

function InspectorBody(props: InspectorProps) {
  const { candidate } = props
  const name = splitPath(candidate.path).name
  const project = candidate.project === null ? null : splitPath(candidate.project).name

  return (
    <>
      <div>
        <p className="font-mono text-2xl leading-none tracking-[-0.03em]">
          {formatBytes(candidate.size)}
        </p>
        <p className="mt-2 font-mono wrap-anywhere text-foreground">{candidate.path}</p>
      </div>
      <div className="flex flex-wrap items-center gap-2 rounded-lg border bg-muted px-3 py-2">
        <Swatch color={ecoColor(candidate.ecosystem)} />
        <span className="measured text-foreground">{name}/</span>
        {candidate.marker === null ? (
          <span className="text-muted-foreground">is a tool cache</span>
        ) : (
          <>
            <span className="text-muted-foreground">is next to</span>
            <span className="measured text-foreground">{candidate.marker}</span>
          </>
        )}
      </div>
      <InspectorFacts candidate={candidate} />
      <hr className="m-0 border-0 border-t" />
      <div className="grid gap-2">
        <Button
          variant="default"
          className="w-full justify-start"
          disabled={props.busy}
          onClick={props.onTrash}
        >
          <Trash2 aria-hidden="true" />
          Move to Trash
        </Button>
        {candidate.clean_cmd !== null && (
          <Button
            variant="outline"
            className="w-full justify-start"
            disabled={props.busy}
            onClick={props.onRun}
          >
            <SquareTerminal aria-hidden="true" />
            Run {candidate.clean_cmd}
          </Button>
        )}
        <Button
          variant="ghost"
          className="w-full justify-start"
          disabled={props.busy}
          onClick={props.onIgnore}
        >
          <EyeOff aria-hidden="true" />
          Ignore this folder
        </Button>
        {candidate.project !== null && (
          <Button
            variant="ghost"
            className="w-full justify-start"
            disabled={props.busy}
            onClick={() => props.onProtect(candidate.project ?? '')}
          >
            <Shield aria-hidden="true" />
            Protect {project}
          </Button>
        )}
        <Button
          variant="destructive"
          className="w-full justify-start"
          disabled={props.busy}
          onClick={props.onDelete}
        >
          Delete permanently
        </Button>
      </div>
      {props.output !== null && <CommandConsole output={props.output} />}
    </>
  )
}

/** The details of the current item: what it is, the marker that proves it, and the actions. */
export function Inspector(props: InspectorProps) {
  return (
    <Card
      role="region"
      aria-label="Selected item"
      className="sticky top-[calc(6.5rem+1rem)] grid gap-4 p-4 max-xl:static"
    >
      <Boundary resetKey={props.candidate.path}>
        <InspectorBody {...props} />
      </Boundary>
    </Card>
  )
}
