import type { Candidate } from '@dclean/api'
import { Card, CardAction, CardContent, CardHeader, CardTitle } from '@dclean/ui/components/card'
import { Segmented } from '@dclean/ui/patterns/segmented'
import { Link } from '@tanstack/react-router'
import { useState } from 'react'

import { RuleCell } from '@/components/data'
import { ecoColor } from '@/lib/ecosystems'
import { formatBytes, percent } from '@/lib/format'

type Scope = 'all' | 'artifacts' | 'caches'

const SCOPES = [
  { value: 'all', label: 'All' },
  { value: 'artifacts', label: 'Projects' },
  { value: 'caches', label: 'Tool caches' },
] as const

interface Row {
  ecosystem: string
  art: number
  cache: number
}

function totals(candidates: Candidate[], caches: Candidate[], scope: Scope): Row[] {
  const rows = new Map<string, Row>()
  const add = (item: Candidate, key: 'art' | 'cache') => {
    const row = rows.get(item.ecosystem) ?? { ecosystem: item.ecosystem, art: 0, cache: 0 }
    row[key] += item.size
    rows.set(item.ecosystem, row)
  }
  if (scope !== 'caches') {
    candidates.forEach((item) => add(item, 'art'))
  }
  if (scope !== 'artifacts') {
    caches.forEach((item) => add(item, 'cache'))
  }
  return [...rows.values()]
    .filter((row) => row.art + row.cache > 0)
    .toSorted((a, b) => b.art + b.cache - (a.art + a.cache))
}

/** The reclaimable space of each ecosystem: solid in projects, faint in tool caches. */
export function EcosystemPanel({
  candidates,
  caches,
}: {
  candidates: Candidate[]
  caches: Candidate[]
}) {
  const [scope, setScope] = useState<Scope>('all')
  const rows = totals(candidates, caches, scope)
  const max = Math.max(1, ...rows.map((row) => row.art + row.cache))
  const sum = rows.reduce((total, row) => total + row.art + row.cache, 0)

  return (
    <Card className="col-span-full">
      <CardHeader>
        <CardTitle>By ecosystem</CardTitle>
        <CardAction>
          <Segmented label="Show" value={scope} options={SCOPES} onValueChange={setScope} />
        </CardAction>
      </CardHeader>
      <CardContent>
        <ul className="m-0 grid list-none gap-2 p-0">
          {rows.map((row) => (
            <li
              key={row.ecosystem}
              className="grid grid-cols-[9rem_minmax(0,1fr)_6.5rem_5rem] items-center gap-3 max-md:grid-cols-[7rem_minmax(0,1fr)_5.5rem]"
            >
              <Link
                to={row.art > 0 ? '/cleanup' : '/caches'}
                search={{ ecosystem: row.ecosystem }}
                className="rounded-sm underline-offset-4 hover:underline focus-visible:outline-2"
                title={row.art > 0 ? 'Show its build artifacts' : 'Show its tool caches'}
              >
                <RuleCell ecosystem={row.ecosystem} />
              </Link>
              <span aria-hidden="true" className="flex h-5 gap-px rounded-r-[2px] bg-muted">
                {row.art > 0 && (
                  <span
                    title={`In projects: ${formatBytes(row.art)}`}
                    style={{
                      width: `${(row.art / max) * 100}%`,
                      background: ecoColor(row.ecosystem),
                    }}
                  />
                )}
                {row.cache > 0 && (
                  <span
                    title={`In tool caches: ${formatBytes(row.cache)}`}
                    className="rounded-r-[2px] opacity-50"
                    style={{
                      width: `${(row.cache / max) * 100}%`,
                      background: ecoColor(row.ecosystem),
                    }}
                  />
                )}
              </span>
              <span className="text-right measured">{formatBytes(row.art + row.cache)}</span>
              <span className="text-right text-xs text-muted-foreground max-md:hidden">
                {percent(row.art + row.cache, sum)}
              </span>
            </li>
          ))}
        </ul>
        {scope === 'all' && (
          <div className="mt-3 flex gap-4 text-xs text-muted-foreground">
            <span className="inline-flex items-center gap-2">
              <i className="h-2 w-3.5 rounded-[1px] bg-foreground/80" />
              In projects
            </span>
            <span className="inline-flex items-center gap-2">
              <i className="h-2 w-3.5 rounded-[1px] bg-foreground/80 opacity-45" />
              In tool caches
            </span>
          </div>
        )}
      </CardContent>
    </Card>
  )
}
