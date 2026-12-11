import { Badge } from '@dclean/ui/components/badge'
import { buttonVariants } from '@dclean/ui/components/button'
import { Popover, PopoverContent, PopoverTrigger } from '@dclean/ui/components/popover'
import { useQuery } from '@tanstack/react-query'
import { Link, useLocation, useRouter } from '@tanstack/react-router'
import { ChevronDown, CircleHelp } from 'lucide-react'
import { useMemo, useState } from 'react'

import { formatCount } from '@/lib/format'
import { useWidthStep } from '@/lib/width-step'

import { DOCS_URL, sectionsOf, type Section, type SectionRoute } from './sections'

const TAB =
  'inline-flex items-center gap-2 -mb-px whitespace-nowrap border-b-2 border-transparent p-3 compact:px-2 text-muted-foreground no-underline transition-colors duration-[120ms] hover:text-foreground rounded-t-md aria-[current=page]:border-primary aria-[current=page]:bg-background aria-[current=page]:font-semibold aria-[current=page]:text-foreground'

const MENU_LINK =
  'flex items-center justify-between gap-2 rounded-sm px-2 py-1.5 text-foreground no-underline hover:bg-muted aria-[current=page]:font-semibold aria-[current=page]:text-primary'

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

function SectionLink({ section, className }: { section: SectionRoute; className: string }) {
  return (
    <Link
      to={section.path}
      activeOptions={{ exact: true, includeSearch: false }}
      className={className}
    >
      {section.label}
      {section.count && <Count query={section.count} />}
    </Link>
  )
}

/** At the narrow step, the tabs fold into a menu that names the current section. */
function SectionsMenu({ sections }: { sections: SectionRoute[] }) {
  const [open, setOpen] = useState(false)
  const pathname = useLocation({ select: (location) => location.pathname })
  const current = sections.find((section) => section.path === pathname)
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger className={buttonVariants({ variant: 'outline', size: 'sm' })}>
        <span className="sr-only">Sections, now </span>
        {current?.label ?? 'Sections'}
        <ChevronDown aria-hidden="true" />
      </PopoverTrigger>
      <PopoverContent align="start" className="w-60 p-1">
        {/* A click on a link moves to its section, so the menu closes. */}
        <div role="presentation" className="grid gap-0.5" onClick={() => setOpen(false)}>
          {sections.map((section) => (
            <SectionLink key={section.id} section={section} className={MENU_LINK} />
          ))}
        </div>
      </PopoverContent>
    </Popover>
  )
}

/** The link to the guide of the current tab on the docs site. */
function GuideLink({ sections }: { sections: SectionRoute[] }) {
  const pathname = useLocation({ select: (location) => location.pathname })
  const current = sections.find((section) => section.path === pathname)
  if (current === undefined) {
    return null
  }
  return (
    <a
      href={`${DOCS_URL}${current.docs}`}
      target="_blank"
      rel="noreferrer"
      className={`${TAB} ms-auto`}
    >
      <CircleHelp aria-hidden="true" className="size-4" />
      <span className="compact:sr-only">Guide</span>
      <span className="sr-only"> for {current.label}</span>
    </a>
  )
}

/** The tab bar: one tab per section that a route declares, or a menu of them at the narrow step. */
export function Tabs() {
  const router = useRouter()
  const sections = useMemo(() => sectionsOf(router), [router])
  const narrow = useWidthStep() === 'narrow'

  return (
    <nav
      aria-label="Sections"
      className="flex [scrollbar-width:none] gap-1 overflow-x-auto border-b bg-muted px-6 compact:px-4 narrow:py-2"
    >
      {narrow ? (
        <SectionsMenu sections={sections} />
      ) : (
        sections.map((section) => (
          <SectionLink key={section.id} section={section} className={TAB} />
        ))
      )}
      <GuideLink sections={sections} />
    </nav>
  )
}
