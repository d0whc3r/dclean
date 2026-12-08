import { Card } from '@dclean/ui/components/card'

import { Swatch } from '@/components/data'
import { Boundary } from '@/components/Failure'
import { ecoColor } from '@/lib/ecosystems'
import { formatBytes, splitPath } from '@/lib/format'

import { ArtifactGuard } from './ArtifactGuard'
import { InspectorActions, type InspectorActionsProps } from './InspectorActions'
import { InspectorFacts } from './InspectorFacts'

type InspectorProps = InspectorActionsProps

function InspectorBody(props: InspectorProps) {
  const { candidate } = props
  const name = splitPath(candidate.path).name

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
      <ArtifactGuard guard={candidate.guard} />
      <InspectorFacts candidate={candidate} />
      <hr className="m-0 border-0 border-t" />
      <InspectorActions {...props} />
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
