import { api, type DockerKind, type DockerStorage } from '@dclean/api'
import { Badge } from '@dclean/ui/components/badge'
import { Button } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { useMutation } from '@tanstack/react-query'

import { Failure } from '@/components/Failure'
import { SimpleTable } from '@/features/analysis/SimpleTable'
import { formatBytes, formatCount } from '@/lib/format'

const KIND_NAME: Record<DockerKind, string> = {
  images: 'Images',
  containers: 'Containers',
  volumes: 'Volumes',
  build_cache: 'Build cache',
}

function unavailable(storage: DockerStorage): string | null {
  const endpoint = storage.endpoint ?? 'the default endpoint'
  switch (storage.state) {
    case 'missing_cli':
      return 'No docker command is on the PATH or in the usual install folders. Install Docker, then read again.'
    case 'engine_unavailable':
      return `The Docker engine at ${endpoint} is stopped or refuses access. Start Docker, then read again.`
    case 'timeout':
      return `The Docker engine at ${endpoint} did not answer within the time limit. It may be busy; read again later.`
    case 'unsupported':
      return 'This Docker CLI printed output that dclean cannot read. Run docker system df to see it.'
    case 'remote':
      return `The current Docker context uses the remote engine ${endpoint}. dclean reads only a local engine and counts nothing from it.`
    case 'ok':
      return null
  }
}

/** What the engine reports, apart from the host disk usage. Volumes are never in the total. */
export function DockerStorageView({ storage }: { storage: DockerStorage }) {
  const message = unavailable(storage)
  if (message !== null) {
    return <p role="status">{message}</p>
  }
  const rows = storage.categories.map((c) => ({
    key: c.kind,
    cells: [
      <>
        {KIND_NAME[c.kind]}
        {c.kind === 'volumes' && (
          <Badge variant="outline" className="ml-2">
            possible user data
          </Badge>
        )}
      </>,
      formatCount(c.count),
      formatCount(c.active),
      formatBytes(c.size_bytes),
      c.kind === 'volumes'
        ? `${formatBytes(c.reclaimable_bytes)}, not counted`
        : formatBytes(c.reclaimable_bytes),
    ],
  }))
  return (
    <div className="grid gap-2">
      <p>
        About {formatBytes(storage.reclaimable_bytes)} reclaimable by the engine estimate, without
        volumes. These numbers come from {storage.endpoint ?? 'the default endpoint'} through docker
        system df, apart from the host disk usage.
      </p>
      <SimpleTable
        caption="Docker engine storage"
        head={['Category', 'Count', 'Active', 'Size', 'Engine estimate']}
        rows={rows}
        empty="The engine reports no category."
      />
    </div>
  )
}

/** Reads the local Docker engine only when the user asks. */
export function DockerPanel() {
  const read = useMutation({ mutationFn: () => api.dockerStorage() })
  return (
    <Card className="grid gap-3 p-4">
      <div className="flex items-center justify-between gap-4">
        <h2 className="text-lg">Docker engine</h2>
        <Button variant="outline" disabled={read.isPending} onClick={() => read.mutate()}>
          {read.data === undefined ? 'Read Docker engine' : 'Read again'}
        </Button>
      </div>
      {read.data === undefined && !read.isError && (
        <p className="text-muted-foreground">
          Images, containers, volumes, and build cache as the local Docker engine reports them.
          dclean only reads them.
        </p>
      )}
      {read.isError && (
        <Failure error={read.error} title="dclean could not read Docker" focus={false}>
          <Button onClick={() => read.mutate()}>Try again</Button>
        </Failure>
      )}
      {read.data !== undefined && <DockerStorageView storage={read.data} />}
    </Card>
  )
}
