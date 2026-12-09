import type { TreeEntry } from '@dclean/api'
import { useNavigate, useSearch } from '@tanstack/react-router'
import { useEffect, useState } from 'react'

import { SectionPending } from '@/features/shell/NoScan'

import { ExplorerFolder, MissingFolder } from './ExplorerFolder'
import { ExplorerHeader, ExplorerNoScan } from './ExplorerHeader'
import { LiveFolder } from './LiveFolder'
import { useEntryInfo, useFolder, useLinkedEntry } from './queries'
import type { ColorBy } from './Treemap'

/** The folder explorer: the path, a treemap, and the list of the children of one folder. */
export function Explorer() {
  const { node = 0, path } = useSearch({ from: '/explorer' })
  const navigate = useNavigate({ from: '/explorer' })
  // A link with a path opens the folder of that path in the last scan.
  const linked = useLinkedEntry(path)
  const target = linked.data?.node
  useEffect(() => {
    if (target !== undefined) {
      void navigate({ search: { node: target }, replace: true })
    }
  }, [target, navigate])
  const { summary, imported, children, crumbs, path: folder, pathOf } = useFolder(node)
  const [artifactsOnly, setArtifactsOnly] = useState(false)
  const [colorBy, setColorBy] = useState<ColorBy>('cleanable')
  const infoOf = useEntryInfo(pathOf, imported != null)

  // A path that the last scan does not have, such as a tool cache, is read from disk.
  if (path !== undefined && linked.isError) {
    return <LiveFolder path={path} />
  }
  if (summary == null) {
    return <ExplorerNoScan />
  }
  const entries = (children.data ?? []).filter(
    (entry) => !artifactsOnly || entry.cleanable_bytes > 0,
  )
  const open = (entry: TreeEntry) => {
    if (entry.is_dir) {
      void navigate({ search: { node: entry.node } })
    }
  }
  const up = () => {
    const parent = crumbs.at(-2)
    if (parent !== undefined) {
      void navigate({ search: { node: parent.node } })
    }
  }

  return (
    <div className="grid gap-4">
      <ExplorerHeader
        crumbs={crumbs}
        folder={folder}
        imported={imported ?? null}
        artifactsOnly={artifactsOnly}
        onArtifactsOnly={setArtifactsOnly}
        colorBy={colorBy}
        onColorBy={setColorBy}
      />
      {children.isError && <MissingFolder message={children.error.message} />}
      {children.isPending && <SectionPending label="Reading the folder" />}
      {children.isSuccess && (
        // A new folder starts with the first row, no selection, and no menu.
        <ExplorerFolder
          key={node}
          entries={entries}
          here={crumbs.at(-1)?.name ?? 'the scan root'}
          colorBy={colorBy}
          readOnly={imported != null}
          infoOf={infoOf}
          onOpen={open}
          onUp={up}
          filtered={{ total: children.data.length, onShowAll: () => setArtifactsOnly(false) }}
        />
      )}
    </div>
  )
}
