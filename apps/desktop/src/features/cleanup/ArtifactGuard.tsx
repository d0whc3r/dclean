import type { Guard } from '@dclean/api'

import { formatCount } from '@/lib/format'

const NOTE = 'grid gap-1 rounded-lg border px-3 py-2'

/**
 * The evidence of the guard of a project artifact: the files that Git tracks in it, the tool that
 * uses it now, or why the check could not run. Shows nothing for a clear artifact or a cache.
 */
export function ArtifactGuard({ guard }: { guard: Guard | null }) {
  switch (guard?.kind) {
    case 'tracked':
      return (
        <div role="note" className={`${NOTE} border-destructive/40 bg-destructive/10`}>
          <p className="m-0 text-foreground">
            Git tracks {formatCount(guard.count)} {guard.count === 1 ? 'file' : 'files'} in this
            folder. dclean refuses to clean it and never selects it.
          </p>
          <ul className="m-0 grid gap-0.5 ps-4 font-mono text-xs">
            {guard.examples.map((path) => (
              <li key={path} className="wrap-anywhere">
                {path}
              </li>
            ))}
          </ul>
        </div>
      )
    case 'busy':
      return (
        <div role="note" className={`${NOTE} border-destructive/40 bg-destructive/10`}>
          <p className="m-0 text-foreground">
            {guard.tool} is using this folder now. dclean refuses to clean it until it ends.
          </p>
          <p className="m-0 font-mono text-xs wrap-anywhere">{guard.scope}</p>
        </div>
      )
    case 'unknown':
      return (
        <div role="note" className={`${NOTE} border-primary/40 bg-primary/10`}>
          <p className="m-0 text-foreground">
            dclean could not check this folder: {guard.reason}. Bulk selection skips it; you can
            still clean it here.
          </p>
        </div>
      )
    case 'clear':
    case undefined:
      return null
  }
}
