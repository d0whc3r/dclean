import { Swatch } from '@/components/data'
import { Boundary } from '@/components/Failure'
import { GitStateNote } from '@/components/GitState'
import { SidePanel } from '@/components/SidePanel'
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
      <ArtifactGuard guard={candidate.guard ?? null} />
      <GitStateNote path={candidate.path} />
      <InspectorFacts candidate={candidate} />
      <hr className="m-0 border-0 border-t" />
      <InspectorActions {...props} />
    </>
  )
}

/**
 * The details of the current item: what it is, the marker that proves it, and the actions. Below
 * the wide step it is a drawer, which shows while `open`.
 */
export function Inspector({
  open,
  onClose,
  ...props
}: InspectorProps & { open: boolean; onClose: () => void }) {
  return (
    <SidePanel
      title="Selected item"
      open={open}
      onClose={onClose}
      className="grid max-h-[inherit] gap-4 overflow-y-auto p-4"
    >
      <Boundary resetKey={props.candidate.path}>
        <InspectorBody {...props} />
      </Boundary>
    </SidePanel>
  )
}
