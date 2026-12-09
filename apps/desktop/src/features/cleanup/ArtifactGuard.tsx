import type { Guard } from '@dclean/api'

import { formatCount } from '@/lib/format'

const NOTE = 'grid gap-1 rounded-lg border px-3 py-2'

function deviceSupportNote(family: string, version: string | null, newest: boolean): string {
  if (version === null) {
    return `dclean cannot read the ${family} version from the folder name. It only reports this folder.`
  }
  if (newest) {
    return `${family} ${version} is the newest ${family} DeviceSupport version. dclean keeps it and refuses to clean it.`
  }
  return `${family} ${version} is older than the newest ${family} version, which dclean keeps. Bulk selection skips it; you can clean it here.`
}

/**
 * The evidence of the guard of a project artifact: the files that Git tracks in it, the tool that
 * uses it now, or why the check could not run; or the version or archive identity of an Xcode
 * entry and whether dclean keeps it. Shows nothing for a clear artifact or another cache.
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
    case 'device_support':
      return (
        <div role="note" className={`${NOTE} border-primary/40 bg-primary/10`}>
          <p className="m-0 text-foreground">
            {deviceSupportNote(guard.family, guard.version ?? null, guard.newest)}
          </p>
        </div>
      )
    case 'archive':
      return (
        <div role="note" className={`${NOTE} border-primary/40 bg-primary/10`}>
          <p className="m-0 text-foreground">
            An Xcode archive holds the app and its dSYMs, which symbolicate the crash reports of
            that build. dclean only lists it.
          </p>
          <p className="m-0 text-xs">
            {[guard.name, guard.version, guard.build && `(${guard.build})`, guard.date]
              .filter(Boolean)
              .join(' ')}
          </p>
        </div>
      )
    case 'clear':
    case 'container_engine':
    case undefined:
      return null
  }
}
