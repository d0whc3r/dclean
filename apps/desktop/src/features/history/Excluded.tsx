import { Card, CardContent, CardHeader, CardTitle } from '@dclean/ui/components/card'
import { useQuery } from '@tanstack/react-query'

import { PathText } from '@/components/data'
import { throwWhenEmpty } from '@/lib/section-queries'

import { configQuery } from './queries'

/** The paths that dclean leaves alone: the ignored ones and the protected projects. */
export function Excluded() {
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
