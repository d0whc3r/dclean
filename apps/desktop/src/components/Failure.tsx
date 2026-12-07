import { Button } from '@dclean/ui/components/button'
import { useQueryErrorResetBoundary } from '@tanstack/react-query'
import { CatchBoundary, type ErrorComponentProps } from '@tanstack/react-router'
import { Copy, TriangleAlert } from 'lucide-react'
import { useEffect, useRef, useState, type ReactNode } from 'react'

import { currentRoute, describeError, errorDetails, errorMessage, logOnce } from '@/lib/errors'

type CopyState = 'idle' | 'copied' | 'failed'

const COPY_STATUS: Record<CopyState, string> = {
  idle: '',
  copied: 'Copied the details.',
  failed: 'The clipboard is not available. Select the details below and copy them.',
}

/** "Copy details", with the details in a disclosure to select by hand when the clipboard fails. */
function CopyDetails({ details }: { details: string }) {
  const [state, setState] = useState<CopyState>('idle')
  async function copy() {
    try {
      await navigator.clipboard.writeText(details)
      setState('copied')
    } catch {
      setState('failed')
    }
  }
  return (
    <>
      <Button variant="outline" onClick={() => void copy()}>
        <Copy aria-hidden="true" />
        Copy details
      </Button>
      <p aria-live="polite" className="basis-full text-xs text-muted-foreground empty:hidden">
        {COPY_STATUS[state]}
      </p>
      <details open={state === 'failed'} className="basis-full text-xs text-muted-foreground">
        <summary className="cursor-pointer">Details</summary>
        <pre className="m-0 mt-2 overflow-auto rounded-xl border bg-muted p-3 font-mono whitespace-pre-wrap text-foreground/80 select-all">
          {details}
        </pre>
      </details>
    </>
  )
}

/**
 * The body of every error state: what happened, what it means, what to do, the message, and the
 * actions. A page or a section moves the focus to the heading; a panel announces itself instead,
 * so it does not take the focus from another panel.
 */
export function Failure({
  error,
  title,
  focus,
  children,
}: {
  error: unknown
  /** The title of an error of the app code. An error of the core has its own title. */
  title: string
  focus: boolean
  /** The actions, before "Copy details". */
  children: ReactNode
}) {
  const heading = useRef<HTMLHeadingElement>(null)
  const [at] = useState(() => new Date())
  const copy = describeError(error, title)
  // A page or a section has no other h1 while it fails; a panel sits under the h1 of its section.
  const Heading = focus ? 'h1' : 'h2'

  useEffect(() => {
    logOnce(error, `${copy.title} at ${currentRoute()}`)
    if (focus) {
      heading.current?.focus()
    }
  }, [error, copy.title, focus])

  return (
    <div role={focus ? undefined : 'alert'} className="grid justify-items-start gap-3">
      <TriangleAlert aria-hidden="true" className="size-6 text-destructive" />
      <Heading ref={heading} tabIndex={-1} className="text-lg outline-none">
        {copy.title}
      </Heading>
      <p className="max-w-[70ch] text-foreground/80">{copy.meaning}</p>
      <p className="max-w-[70ch] measured wrap-anywhere text-muted-foreground">
        {errorMessage(error)}
      </p>
      <p className="max-w-[70ch] text-foreground/80">{copy.action}</p>
      <div className="flex w-full flex-wrap items-center gap-2">
        {children}
        <CopyDetails details={errorDetails(error, at)} />
      </div>
    </div>
  )
}

/**
 * "Try again" for a boundary: it lets the failed queries below read again, then renders the
 * children again.
 */
export function TryAgain({ reset, primary }: { reset: () => void; primary?: boolean }) {
  const queries = useQueryErrorResetBoundary()
  return (
    <Button
      variant={primary === true ? 'default' : 'outline'}
      onClick={() => {
        queries.reset()
        reset()
      }}
    >
      Try again
    </Button>
  )
}

function PanelError({ error, reset }: ErrorComponentProps) {
  return (
    <div className="p-6">
      <Failure error={error} title="This panel failed" focus={false}>
        <TryAgain reset={reset} />
      </Failure>
    </div>
  )
}

/**
 * Catches a failure of one panel, so the rest of the view stays. It goes inside the panel, and the
 * failure takes the place of the content. A new `resetKey`, such as another item, clears it.
 */
export function Boundary({
  resetKey = '',
  children,
}: {
  resetKey?: string | number
  children: ReactNode
}) {
  return (
    <CatchBoundary getResetKey={() => resetKey} errorComponent={PanelError}>
      {children}
    </CatchBoundary>
  )
}
