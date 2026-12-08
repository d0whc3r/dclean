import { Badge } from '@dclean/ui/components/badge'
import { useQuery } from '@tanstack/react-query'
import { Link, useRouter } from '@tanstack/react-router'
import { useMemo } from 'react'

import { formatCount } from '@/lib/format'

import { sectionsOf, type Section } from './sections'

const TAB =
  'inline-flex items-center gap-2 -mb-px whitespace-nowrap border-b-2 border-transparent p-3 text-muted-foreground no-underline transition-colors duration-[120ms] hover:text-foreground rounded-t-md aria-[current=page]:border-primary aria-[current=page]:bg-background aria-[current=page]:font-semibold aria-[current=page]:text-foreground'

function Count({ query }: { query: NonNullable<Section['count']> }) {
  const count = useQuery({ queryKey: query.queryKey, queryFn: query.queryFn }).data?.length
  if (count === undefined) {
    return null
  }
  return (
    <Badge variant="secondary" className="measured">
      {formatCount(count)}
    </Badge>
  )
}

/** The tab bar: one tab per section that a route declares. */
export function Tabs() {
  const router = useRouter()
  const sections = useMemo(() => sectionsOf(router), [router])

  return (
    <nav
      aria-label="Sections"
      className="flex [scrollbar-width:none] gap-1 overflow-x-auto border-b bg-muted px-6"
    >
      {sections.map((section) => (
        <Link
          key={section.id}
          to={section.path}
          activeOptions={{ exact: true, includeSearch: false }}
          className={TAB}
        >
          {section.label}
          {section.count && <Count query={section.count} />}
        </Link>
      ))}
    </nav>
  )
}
