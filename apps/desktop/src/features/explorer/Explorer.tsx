import { useNavigate, useSearch } from '@tanstack/react-router'
import { useEffect, useState } from 'react'

import { SectionPending } from '@/features/shell/NoScan'

import { ExplorerFolder, MissingFolder } from './ExplorerFolder'
import { ExplorerHeader, ExplorerNoScan } from './ExplorerHeader'
import { useFolderHistory } from './folder-history'
import { useKeptEntries } from './kept-entries'
import { LiveFolder } from './LiveFolder'
import { useEntryInfo, useFolder, useLinkedEntry } from './queries'
import type { TreemapMode } from './treemap-mode'

/**
 * The tile that takes the focus when the next folder opens from the keyboard of the treemap: it
 * applies once, and only to a folder other than the one where it was set.
 */
function useTileFocus(node: number) {
  const [pending, setPending] = useState<{ from: number; node: number } | null>(null)
  return {
    focusNode: pending !== null && pending.from !== node ? pending.node : null,
    focusNext: (target: number | null) =>
      setPending(target === null ? null : { from: node, node: target }),
  }
}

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
  const { summary, imported, grafted, children, crumbs, path: folder, pathOf } = useFolder(node)
  const [artifactsOnly, setArtifactsOnly] = useState(false)
  const [mode, setMode] = useState<TreemapMode>({ area: 'size', color: 'eco' })
  const [depth, setDepth] = useState(2)
  const { focusNode, focusNext } = useTileFocus(node)
  const kept = useKeptEntries(children, `${node} ${artifactsOnly}`)
  const infoOf = useEntryInfo(pathOf, imported != null)
  // A folder that Back or Forward leaves from a tile gives the focus to its tile, as Backspace does.
  const history = useFolderHistory(path === undefined ? node : undefined, (to, fromTile) => {
    focusNext(fromTile ? node : null)
    void navigate({ search: { node: to } })
  })

  // A path that the last scan does not have, such as a tool cache, is read from disk.
  if (path !== undefined && linked.isError) {
    return <LiveFolder path={path} />
  }
  if (summary == null) {
    return <ExplorerNoScan />
  }
  // An artifact row that a cleanup emptied keeps its place too.
  const entries = kept.rows.filter(
    (entry) => !artifactsOnly || (kept.first.get(entry.name) ?? entry).cleanable_bytes > 0,
  )
  const open = (entry: { is_dir: boolean; node: number }) => {
    if (entry.is_dir) {
      history.visit(entry.node)
    }
  }
  const up = () => history.visit(crumbs.at(-2)?.node)

  return (
    <div className="grid gap-4">
      <ExplorerHeader
        crumbs={crumbs}
        folder={folder}
        imported={imported ?? null}
        grafted={grafted}
        artifactsOnly={artifactsOnly}
        onArtifactsOnly={setArtifactsOnly}
        mode={mode}
        onMode={setMode}
        depth={depth}
        onDepth={setDepth}
        onBack={history.back}
        onForward={history.forward}
        onCrumb={history.record}
      />
      {children.isError && <MissingFolder message={children.error.message} />}
      {children.isPending && <SectionPending label="Reading the folder" />}
      {children.isSuccess && (
        // A new folder starts with the first row, no selection, and no menu.
        <ExplorerFolder
          key={node}
          entries={entries}
          gone={kept.gone}
          here={crumbs.at(-1)?.name ?? 'the scan root'}
          mode={mode}
          readOnly={imported != null}
          infoOf={infoOf}
          onOpen={open}
          onUp={up}
          tiles={{
            depth,
            focusNode,
            onFocused: () => focusNext(null),
            onEnter: (entry) => {
              open(entry)
              focusNext(entry.node)
            },
            onUp: () => {
              up()
              focusNext(node)
            },
          }}
          filtered={{ total: children.data.length, onShowAll: () => setArtifactsOnly(false) }}
        />
      )}
    </div>
  )
}
