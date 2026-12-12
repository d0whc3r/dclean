import { api } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { useQuery } from '@tanstack/react-query'
import { ArrowUp, Folder, HardDrive } from 'lucide-react'
import { useState } from 'react'

import { formatBytes } from '@/lib/format'

/**
 * Browses the folders of the server for `dclean web`, which has no native folder dialog. The
 * mounted volumes go above the folders, and a click opens the mount point of one.
 */
export function FolderBrowser({
  start,
  onPick,
}: {
  start: string | null
  onPick: (path: string) => void
}) {
  const [path, setPath] = useState(start)
  const list = useQuery({
    queryKey: ['folders', path],
    queryFn: () => api.listFolders(path),
    retry: false,
  })
  const volumes = useQuery({
    queryKey: ['volumes'],
    queryFn: api.listVolumes,
    retry: false,
    // A drive can mount or unmount between two opens of the browser.
    staleTime: 0,
  })
  const data = list.data

  return (
    <div className="grid min-w-0 grid-cols-1 gap-2">
      <div className="flex items-center gap-2">
        <Button
          type="button"
          variant="outline"
          size="icon-sm"
          disabled={data?.parent == null}
          onClick={() => setPath(data?.parent ?? null)}
          aria-label="Open the parent folder"
        >
          <ArrowUp aria-hidden="true" />
        </Button>
        <span className="min-w-0 truncate measured text-sm">{data?.path ?? path ?? '~'}</span>
      </div>
      {volumes.isError && (
        <p role="alert" className="text-sm text-destructive">
          {volumes.error.message}
        </p>
      )}
      {volumes.data !== undefined && volumes.data.length > 0 && (
        <ul className="max-h-32 overflow-y-auto rounded-md border" aria-label="Volumes">
          {volumes.data.map((volume) => (
            <li key={volume.mount}>
              <button
                type="button"
                className="flex w-full items-center gap-2 px-2 py-1 text-left text-sm hover:bg-muted"
                title={volume.mount}
                aria-current={data?.path === volume.mount ? 'location' : undefined}
                onClick={() => setPath(volume.mount)}
              >
                <HardDrive aria-hidden="true" className="size-4 shrink-0" />
                <span className="min-w-0 flex-1 truncate">{volume.name}</span>
                <span className="shrink-0 measured text-muted-foreground">
                  {formatBytes(volume.free_bytes)} free of {formatBytes(volume.total_bytes)}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
      {list.isError && (
        <p role="alert" className="text-sm text-destructive">
          {list.error.message}
        </p>
      )}
      <ul className="max-h-64 overflow-y-auto rounded-md border" aria-label="Folders">
        {data?.folders.map((folder) => (
          <li key={folder.path}>
            <button
              type="button"
              className="flex w-full items-center gap-2 px-2 py-1 text-left text-sm hover:bg-muted disabled:opacity-50"
              disabled={!folder.readable}
              onClick={() => setPath(folder.path)}
            >
              <Folder aria-hidden="true" className="size-4 shrink-0" />
              <span className="truncate">{folder.name}</span>
            </button>
          </li>
        ))}
        {data?.folders.length === 0 && (
          <li className="px-2 py-1 text-sm text-muted-foreground">No folders here.</li>
        )}
      </ul>
      <Button type="button" disabled={data === undefined} onClick={() => data && onPick(data.path)}>
        Use this folder
      </Button>
    </div>
  )
}
