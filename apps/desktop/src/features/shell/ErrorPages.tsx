import { Button, buttonVariants } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { Link, useLocation, type ErrorComponentProps } from '@tanstack/react-router'
import { SearchX } from 'lucide-react'
import { useEffect, useRef } from 'react'

import { StateBlock } from '@/components/data'
import { Failure, TryAgain } from '@/components/Failure'

import { Unreachable } from './Unreachable'

function OverviewLink() {
  return (
    <Link to="/" className={buttonVariants({ variant: 'ghost' })}>
      Go to Overview
    </Link>
  )
}

/** The error of one section. The top bar and the tabs stay, so the user can go elsewhere. */
export function SectionError({ error, reset }: ErrorComponentProps) {
  return (
    <Card className="p-6">
      <Failure error={error} title="This section failed" focus>
        <TryAgain reset={reset} primary />
        <OverviewLink />
      </Failure>
    </Card>
  )
}

/** The error of the shell: the top bar or the tabs failed, so the error takes the window. */
export function RootError({ error }: ErrorComponentProps) {
  return (
    <Unreachable error={error}>
      <Button onClick={() => window.location.reload()}>Reload dclean</Button>
    </Unreachable>
  )
}

/** The page of a route that does not exist, inside the shell. */
export function NotFound() {
  const pathname = useLocation({ select: (location) => location.pathname })
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => heading.current?.focus(), [])
  return (
    <Card className="p-0">
      <StateBlock>
        <SearchX aria-hidden="true" className="size-6 text-muted-foreground" />
        <h1 ref={heading} tabIndex={-1} className="text-lg outline-none">
          This page does not exist
        </h1>
        <p className="text-muted-foreground">
          dclean has no section at <span className="measured text-foreground/80">{pathname}</span>.
          The link may be old, or the address has a typo.
        </p>
        <OverviewLink />
      </StateBlock>
    </Card>
  )
}
