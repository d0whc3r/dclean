import { Card, CardContent, CardHeader, CardTitle } from '@dclean/ui/components/card'
import { useQuery } from '@tanstack/react-query'

import { PathText } from '@/components/data'
import { ViewHead } from '@/components/ViewHead'
import { SectionPending } from '@/features/shell/NoScan'
import { throwWhenEmpty } from '@/lib/section-queries'

import { Cleanups } from './Cleanups'
import { configQuery, historyQuery } from './queries'

function Excluded() {
  const config = useQuery({ ...configQuery, throwOnError: throwWhenEmpty }).data?.config
  const paths = [
    ...(config?.ignored ?? []).map((path) => ({ path, kind: 'Ignored' })),
    ...(config?.protected ?? []).map((path) => ({ path, kind: 'Protected' })),
  ]
  return (
    <Card>
      <CardHeader>
        <CardTitle>Ignored and protected</CardTitle>
      </CardHeader>
      <CardContent>
        {paths.length === 0 ? (
          <p className="text-muted-foreground">
            Nothing is ignored. Use Ignore on an item to stop dclean from proposing it, or Protect
            to keep a whole project out of every scan.
          </p>
        ) : (
          <ul className="m-0 grid list-none gap-2 p-0">
            {paths.map(({ path, kind }) => (
              <li key={`${kind} ${path}`} className="flex items-baseline justify-between gap-3">
                <PathText path={path} />
                <span className="text-xs text-muted-foreground">{kind}</span>
              </li>
            ))}
          </ul>
        )}
      </CardContent>
    </Card>
  )
}

/** The cleanups of this session, and the paths that dclean leaves alone. */
export function History() {
  const entries = useQuery({ ...historyQuery, throwOnError: throwWhenEmpty }).data
  if (entries === undefined) {
    return <SectionPending label="Reading the history" />
  }
  return (
    <section aria-labelledby="history-h" className="grid content-start gap-4">
      <ViewHead id="history-h" title="History" />
      <div className="grid grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)] items-start gap-4 max-xl:grid-cols-1">
        <Cleanups entries={entries} />
        <Excluded />
      </div>
    </section>
  )
}
