import { Badge } from '@dclean/ui/components/badge'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import type * as React from 'react'

import { formatCount } from '@/lib/format'
import { cachesQuery, candidatesQuery, rulesQuery } from '@/lib/queries'

const TAB =
  'inline-flex items-center gap-2 -mb-px whitespace-nowrap border-b-2 border-transparent p-3 text-muted-foreground no-underline transition-colors duration-[120ms] hover:text-foreground aria-[current=page]:border-primary aria-[current=page]:text-foreground'

function Count({ value }: { value: number | undefined }) {
  if (value === undefined) {
    return null
  }
  return (
    <Badge variant="secondary" className="measured">
      {formatCount(value)}
    </Badge>
  )
}

function Tab(props: {
  to: '/' | '/explorer' | '/cleanup' | '/caches' | '/rules' | '/history'
  children: React.ReactNode
}) {
  return (
    <Link to={props.to} activeOptions={{ exact: true }} className={TAB}>
      {props.children}
    </Link>
  )
}

/** The six sections of the app. */
export function Tabs() {
  const candidates = useQuery(candidatesQuery).data
  const caches = useQuery(cachesQuery).data
  const rules = useQuery(rulesQuery).data

  return (
    <nav
      aria-label="Sections"
      className="flex [scrollbar-width:none] gap-1 overflow-x-auto border-b bg-muted px-6"
    >
      <Tab to="/">Overview</Tab>
      <Tab to="/explorer">Explorer</Tab>
      <Tab to="/cleanup">
        Cleanup <Count value={candidates?.length} />
      </Tab>
      <Tab to="/caches">
        Tool caches <Count value={caches?.length} />
      </Tab>
      <Tab to="/rules">
        Rules <Count value={rules?.length} />
      </Tab>
      <Tab to="/history">History</Tab>
    </nav>
  )
}
