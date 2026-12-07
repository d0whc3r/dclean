import type { CommandOutput } from '@dclean/api'
import { cn } from '@dclean/ui/lib/utils'

import { Boundary } from '@/components/Failure'

/** The output of an official clean command, as a terminal would show it. */
function ConsoleOutput({ output, className }: { output: CommandOutput; className?: string }) {
  const ok = output.status === 0
  return (
    <pre
      className={cn(
        'm-0 max-h-56 overflow-auto rounded-xl border bg-muted p-4 font-mono text-xs whitespace-pre-wrap text-foreground/80',
        className,
      )}
    >
      <span className="text-info">$ {output.command}</span>
      {'\n'}
      {output.stdout}
      {output.stderr !== '' && <span className="text-destructive">{output.stderr}</span>}
      {'\n'}
      <span className={ok ? 'text-success' : 'text-destructive'}>
        {output.status === null ? 'stopped by a signal' : `exit ${output.status}`}
      </span>
      {ok && '. dclean measures the folder again after the command ends.'}
    </pre>
  )
}

/** ConsoleOutput in a boundary, so a failure stays in this panel. */
export function CommandConsole(props: Parameters<typeof ConsoleOutput>[0]) {
  return (
    <Boundary resetKey={props.output.command}>
      <ConsoleOutput {...props} />
    </Boundary>
  )
}
