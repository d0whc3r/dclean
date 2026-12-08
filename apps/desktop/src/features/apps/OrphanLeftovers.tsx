import { api, type OrphanLeftover, type OrphanReport } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { useMutation } from '@tanstack/react-query'
import { FolderOpen, Search, TriangleAlert } from 'lucide-react'

import { PathText } from '@/components/data'
import { formatBytes, formatCount, sumSizes } from '@/lib/format'

import { CONFIDENCE } from './plan'

const SHOWN = 20

/** One leftover with its evidence and its only action: show it in the file manager. */
function Row({ item }: { item: OrphanLeftover }) {
  const reveal = useMutation({ mutationFn: () => api.revealPath(item.path) })
  return (
    <tr className="border-t">
      <td className="py-1 pr-3">
        <PathText path={item.path} />
        {reveal.error !== null && (
          <p role="alert" className="text-destructive">
            {reveal.error.message}
          </p>
        )}
      </td>
      <td className="pr-3">{item.location}</td>
      <td className="pr-3 font-mono">{item.id}</td>
      <td className="pr-3 text-right measured">{formatBytes(item.size)}</td>
      <td className="pr-3">{CONFIDENCE[item.confidence].label}</td>
      <td>
        <Button
          variant="ghost"
          size="sm"
          aria-label={`Show ${item.path} in folder`}
          disabled={reveal.isPending}
          onClick={() => reveal.mutate()}
        >
          <FolderOpen aria-hidden="true" />
          Show in folder
        </Button>
      </td>
    </tr>
  )
}

function Report({ report }: { report: OrphanReport }) {
  const { items, incomplete } = report
  return (
    <div className="grid gap-2">
      {incomplete.length > 0 && (
        <div role="status" className="grid gap-1 text-muted-foreground">
          <p className="flex items-center gap-2">
            <TriangleAlert aria-hidden="true" className="size-4 text-primary" />
            The report is incomplete: dclean could not read every folder.
          </p>
          <ul className="list-disc pl-6">
            {incomplete.map((reason) => (
              <li key={reason}>{reason}</li>
            ))}
          </ul>
        </div>
      )}
      {items.length === 0 ? (
        <p>
          {incomplete.length > 0
            ? 'No leftover is shown, because dclean cannot tell which apps are installed.'
            : 'No cache folder of a removed app was found.'}
        </p>
      ) : (
        <table className="w-full text-sm">
          <caption className="text-left text-muted-foreground">
            {formatCount(items.length)} folders, {formatBytes(sumSizes(items))}
            {items.length > SHOWN && `, the largest ${SHOWN} shown`}
          </caption>
          <thead className="text-left text-muted-foreground">
            <tr>
              <th className="font-normal">Folder</th>
              <th className="font-normal">Location</th>
              <th className="font-normal">App id</th>
              <th className="text-right font-normal">Size</th>
              <th className="font-normal">Confidence</th>
              <th className="font-normal">
                <span className="sr-only">Action</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {items.slice(0, SHOWN).map((item) => (
              <Row key={item.path} item={item} />
            ))}
          </tbody>
        </table>
      )}
    </div>
  )
}

/** The on-demand report of the cache folders of apps removed outside dclean (macOS only). */
export function OrphanLeftovers() {
  const find = useMutation({ mutationFn: () => api.orphanLeftovers() })
  return (
    <section aria-labelledby="orphans-h" className="grid gap-2 rounded-md border p-4">
      <h2 id="orphans-h" className="font-medium">
        Leftovers of removed apps
      </h2>
      <p className="text-muted-foreground">
        Cache folders named after an app that is no longer installed. dclean only reads them: show
        one in its folder to check it.
      </p>
      <div>
        <Button variant="outline" disabled={find.isPending} onClick={() => find.mutate()}>
          <Search aria-hidden="true" />
          {find.data === undefined ? 'Find leftovers' : 'Find again'}
        </Button>
      </div>
      {find.error !== null && (
        <p role="alert" className="text-destructive">
          {find.error.message}
        </p>
      )}
      {find.data !== undefined && <Report report={find.data} />}
    </section>
  )
}
