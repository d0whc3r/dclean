import { api } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Folder, X } from 'lucide-react'

const rootsKey = ['scan-roots']

/** The `[scan] roots` of config.toml: one click scans a root, and the typed folder can be saved. */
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
    mutationFn: ({ path, add }: { path: string; add: boolean }) =>
      add ? api.addScanRoot(path) : api.removeScanRoot(path),
    onSuccess: (list) => client.setQueryData(rootsKey, list),
  })
  const error = roots.error ?? change.error

  return (
    <section className="grid min-w-0 gap-2" aria-label="Saved folders">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-sm font-medium">Saved folders</h3>
        <Button
          type="button"
          variant="outline"
          size="sm"
          disabled={typed === null || change.isPending}
          title={typed === null ? 'Type a folder to save it' : undefined}
          onClick={() => {
            if (typed !== null) {
              change.mutate({ path: typed, add: true })
            }
          }}
        >
          Save this folder
        </Button>
      </div>
      <ul className="max-h-48 overflow-y-auto rounded-md border">
        {roots.data?.map((root, index) => (
          <li key={root.path} className="flex items-center gap-2 px-2 py-1 text-sm">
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
            {index === 0 && <span className="text-xs text-muted-foreground">default</span>}
            <Button
              type="button"
              variant="ghost"
              size="icon-xs"
              disabled={change.isPending}
              aria-label={`Remove ${root.path} from the saved folders`}
              onClick={() => change.mutate({ path: root.path, add: false })}
            >
              <X aria-hidden="true" />
            </Button>
          </li>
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
