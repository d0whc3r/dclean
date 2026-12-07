import type { Job } from '@dclean/api'
import { cn } from '@dclean/ui/lib/utils'

import { Boundary } from '@/components/Failure'

/** The output of the clean command of a job, as a terminal would show it, as the lines arrive. */
function ConsoleOutput({ job, className }: { job: Job; className?: string }) {
  const ended = job.state !== 'queued' && job.state !== 'running'
  return (
    <pre
      aria-label={`Output of the clean command of ${job.path}`}
      className={cn(
        'm-0 max-h-56 overflow-auto rounded-xl border bg-muted p-4 font-mono text-xs whitespace-pre-wrap text-foreground/80',
        className,
      )}
    >
      {job.output.join('\n')}
      {job.output.length > 0 && '\n'}
      {ended && (
        <span className={job.state === 'done' ? 'text-success' : 'text-destructive'}>
          {job.state === 'done'
            ? 'The command ended. dclean measured the folder again.'
            : (job.error ?? 'The command was cancelled.')}
        </span>
      )}
    </pre>
  )
}

/** ConsoleOutput in a boundary, so a failure stays in this panel. */
export function CommandConsole(props: Parameters<typeof ConsoleOutput>[0]) {
  return (
    <Boundary resetKey={props.job.id}>
      <ConsoleOutput {...props} />
    </Boundary>
  )
}
