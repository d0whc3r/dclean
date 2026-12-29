import { api, type ScanRoot } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Folder, X } from 'lucide-react'

const rootsKey = ['scan-roots']

type RootAction = { path: string; kind: 'add' | 'remove' | 'default' }

function defaultButtonTitle(typed: string | null, isAlreadyDefault: boolean): string | undefined {
  if (typed === null) {
    return 'Type a folder to set it as default'
  }
  if (isAlreadyDefault) {
    return 'Already the default folder'
  }
  return undefined
}

function SavedRootRow({
  root,
  isDefault,
  busy,
  onScan,
  onAction,
}: {
  root: ScanRoot
  isDefault: boolean
  busy: boolean
  onScan: (root: string) => void
  onAction: (action: RootAction) => void
}) {
  return (
    <li className="flex items-center gap-2 px-2 py-1 text-sm">
      <button
        type="button"
        className="flex min-w-0 flex-1 items-center gap-2 rounded-sm text-left hover:bg-muted focus-visible:outline-2 disabled:opacity-50"
        disabled={!root.exists}
        title={root.exists ? undefined : 'Connect its disk, or remove it'}
        onClick={() => onScan(root.path)}
      >
        <Folder aria-hidden="true" className="size-4 shrink-0" />
        <span className="truncate measured">{root.path}</span>
      </button>
      {!root.exists && <span className="text-xs text-destructive">not found</span>}
      {isDefault ? (
        <span className="text-xs text-muted-foreground">default</span>
      ) : (
        <Button
          type="button"
          variant="ghost"
          size="xs"
          disabled={!root.exists || busy}
          title={root.exists ? undefined : 'Connect its disk before setting it as default'}
          aria-label={`Set ${root.path} as the default scan folder`}
          onClick={() => onAction({ path: root.path, kind: 'default' })}
        >
          Make default
        </Button>
      )}
      <Button
        type="button"
        variant="ghost"
        size="icon-xs"
        disabled={busy}
        aria-label={`Remove ${root.path} from the saved folders`}
        onClick={() => onAction({ path: root.path, kind: 'remove' })}
      >
        <X aria-hidden="true" />
      </Button>
    </li>
  )
}

/** The `[scan] roots` of config.toml: one click scans a root, and the user can save or set the default. */
export function SavedRoots({
  typed,
  onScan,
}: {
  typed: string | null
  onScan: (root: string) => void
}) {
  const client = useQueryClient()
  // A disk can come or go while the dialog is closed, so each open reads the list again.
  const roots = useQuery({
    queryKey: rootsKey,
    queryFn: api.scanRoots,
    retry: false,
    refetchOnMount: 'always',
  })
  const change = useMutation({
    mutationFn: ({ path, kind }: RootAction) => {
      if (kind === 'add') {
        return api.addScanRoot(path)
      }
      if (kind === 'default') {
        return api.setDefaultScanRoot(path)
      }
      return api.removeScanRoot(path)
    },
    onSuccess: (list) => client.setQueryData(rootsKey, list),
  })
  const error = roots.error ?? change.error
  const isAlreadyDefault = typed !== null && roots.data?.[0]?.path === typed

  return (
    <section className="grid min-w-0 gap-2" aria-label="Saved folders">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h3 className="text-sm font-medium">Saved folders</h3>
        <div className="flex items-center gap-1.5">
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={typed === null || isAlreadyDefault || change.isPending}
            title={defaultButtonTitle(typed, isAlreadyDefault)}
            onClick={() => {
              if (typed !== null) {
                change.mutate({ path: typed, kind: 'default' })
              }
            }}
          >
            Set as default
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={typed === null || change.isPending}
            title={typed === null ? 'Type a folder to save it' : undefined}
            onClick={() => {
              if (typed !== null) {
                change.mutate({ path: typed, kind: 'add' })
              }
            }}
          >
            Save this folder
          </Button>
        </div>
      </div>
      <ul className="max-h-48 overflow-y-auto rounded-md border">
        {roots.data?.map((root, index) => (
          <SavedRootRow
            key={root.path}
            root={root}
            isDefault={index === 0}
            busy={change.isPending}
            onScan={onScan}
            onAction={(action) => change.mutate(action)}
          />
        ))}
        {roots.data?.length === 0 && (
          <li className="px-2 py-1 text-sm text-muted-foreground">
            No saved folders. Type a folder and save it to scan it again in one click.
          </li>
        )}
      </ul>
      {error !== null && (
        <p role="alert" className="text-sm text-destructive">
          {error.message}
        </p>
      )}
    </section>
  )
}
