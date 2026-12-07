import { api, type Rule } from '@dclean/api'
import { useQuery } from '@tanstack/react-query'
import { useEffect, useState } from 'react'

import { formatBytes, formatCount } from '@/lib/format'

/** The wait after the last edit before the preview asks the app. */
const PREVIEW_DELAY_MS = 400
const PATHS_SHOWN = 5

function useDebounced<T>(value: T, ms: number): T {
  const [debounced, setDebounced] = useState(value)
  useEffect(() => {
    const timer = setTimeout(() => setDebounced(value), ms)
    return () => clearTimeout(timer)
  }, [value, ms])
  return debounced
}

/**
 * What the draft rule finds now, from `test_rule`: a project rule in the last scan, a cache rule
 * on disk. The app checks the rule first, so an invalid draft shows the reason here.
 */
export function RulePreview({ rule }: { rule: Rule }) {
  const draft = useDebounced(rule, PREVIEW_DELAY_MS)
  const test = useQuery({
    queryKey: ['rule-test', draft],
    queryFn: () => api.testRule(draft),
    retry: false,
  })
  return (
    <div
      role="status"
      aria-live="polite"
      className="grid gap-1 rounded-lg border bg-muted/40 p-3 text-sm"
    >
      <span className="font-medium">Preview</span>
      {test.isError && <span className="text-destructive">{test.error.message}</span>}
      {test.isPending && <span className="text-muted-foreground">Checking the rule</span>}
      {test.data !== undefined && !test.data.scanned && (
        <span className="text-muted-foreground">
          Scan a folder first: a project rule matches the folders of the last scan.
        </span>
      )}
      {test.data?.scanned === true && (
        <>
          <span>
            Finds <span className="measured">{formatCount(test.data.count)}</span>{' '}
            {test.data.count === 1 ? 'folder' : 'folders'},{' '}
            <span className="measured">{formatBytes(test.data.bytes)}</span> now.
          </span>
          <ul className="m-0 grid gap-0.5 p-0 font-mono text-xs text-muted-foreground">
            {test.data.paths.slice(0, PATHS_SHOWN).map((match) => (
              <li key={match.path} className="list-none truncate" title={match.path}>
                {formatBytes(match.bytes)} {match.path}
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  )
}
