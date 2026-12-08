import type { Candidate, ContainerEngine, EngineState, StorageKind } from '@dclean/api'

import { formatBytes } from '@/lib/format'

const KIND_NAME: Record<StorageKind, string> = {
  images: 'Images',
  containers: 'Containers',
  volumes: 'Volumes',
  build_cache: 'Build cache',
}

/** The size cell of an engine that dclean could not read. */
const STATE_LABEL: Record<Exclude<EngineState, 'ok'>, string> = {
  unavailable: 'Stopped',
  timeout: 'No answer',
  unsupported: 'Unreadable',
  remote: 'Remote',
}

/** The container engine of a cache row, or null for a cache folder. */
function engineOf(cache: Candidate): ContainerEngine | null {
  return cache.guard?.kind === 'container_engine' ? cache.guard : null
}

/** The size of a cache, or the state of an engine that dclean could not read. */
export function CacheSize({ cache }: { cache: Candidate }) {
  const engine = engineOf(cache)
  if (engine !== null && engine.state !== 'ok') {
    return STATE_LABEL[engine.state]
  }
  return formatBytes(cache.size)
}

/** What the clean of a cache restores, or the details of a container engine. */
export function CacheDetails({ cache }: { cache: Candidate }) {
  const engine = engineOf(cache)
  if (engine === null) {
    return <span className="block text-xs text-muted-foreground">{cache.restore}</span>
  }
  return <EngineDetails engine={engine} reclaimable={cache.reclaimable_bytes} />
}

function stateMessage(engine: ContainerEngine): string {
  const where = engine.endpoint ?? `the ${engine.cli} engine`
  switch (engine.state) {
    case 'unavailable':
      return `${where} is stopped or refuses access. Start it, then scan again.`
    case 'timeout':
      return `${where} did not answer within the time limit. It may be busy; scan again later.`
    case 'unsupported':
      return `dclean cannot read the output of ${engine.cli} system df.`
    case 'remote':
      return `${where} is not on this machine. dclean never reads it or runs a command on it.`
    case 'ok':
      return ''
  }
}

/**
 * The details of an engine row: the reclaimable space and the size of each category as the engine
 * reports them, or why dclean could not read it. Volumes can hold user data, so they never count.
 */
function EngineDetails({ engine, reclaimable }: { engine: ContainerEngine; reclaimable: number }) {
  if (engine.state !== 'ok') {
    return (
      <span role="status" className="block text-xs text-muted-foreground">
        {stateMessage(engine)}
      </span>
    )
  }
  const categories = engine.categories.map(
    (c) =>
      `${KIND_NAME[c.kind]} ${formatBytes(c.size_bytes)}${c.kind === 'volumes' ? ', never counted' : ''}`,
  )
  return (
    <span className="block text-xs text-muted-foreground">
      {formatBytes(reclaimable)} reclaimable by the engine estimate. {categories.join(' · ')}
    </span>
  )
}
