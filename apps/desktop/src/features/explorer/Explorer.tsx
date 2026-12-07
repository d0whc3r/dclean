import { ApiError, type TreeEntry } from '@dclean/api'
import { Card } from '@dclean/ui/components/card'
import { useQuery } from '@tanstack/react-query'
import { useNavigate, useSearch } from '@tanstack/react-router'
import { useState } from 'react'

import { NoScan, SectionPending } from '@/features/shell/NoScan'
import { childrenQuery, pathQuery, stateQuery, throwWhenEmpty } from '@/lib/queries'

import { ExplorerList } from './ExplorerList'
import { Crumbs, ExplorerOptions, Kbd, MissingFolder, TreemapKey } from './ExplorerParts'
import { Treemap, type ColorBy } from './Treemap'

/** The folder explorer: the path, a treemap, and the list of the children of one folder. */
export function Explorer() {
  const { node = 0 } = useSearch({ from: '/explorer' })
  const navigate = useNavigate({ from: '/explorer' })
  const summary = useQuery(stateQuery).data?.summary
  const children = useQuery({
    ...childrenQuery(node),
    enabled: summary != null,
    // The core refuses a node that the last scan does not have: the view shows MissingFolder.
    throwOnError: (error, query) =>
      throwWhenEmpty(error, query) && !(error instanceof ApiError && error.kind === 'server'),
  })
  const crumbs = useQuery({ ...pathQuery(node), enabled: summary != null }).data ?? []
  const [artifactsOnly, setArtifactsOnly] = useState(false)
  const [colorBy, setColorBy] = useState<ColorBy>('cleanable')
  const [active, setActive] = useState(0)

  if (summary == null) {
    return <NoScan />
  }
  const entries = (children.data ?? []).filter(
    (entry) => !artifactsOnly || entry.cleanable_bytes > 0,
  )
  const here = crumbs.at(-1)?.name ?? 'the scan root'
  const open = (entry: TreeEntry) => {
    if (entry.is_dir) {
      setActive(0)
      void navigate({ search: { node: entry.node } })
    }
  }
  const up = () => {
    const parent = crumbs.at(-2)
    if (parent !== undefined) {
      setActive(0)
      void navigate({ search: { node: parent.node } })
    }
  }

  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap items-center gap-3">
        <h1 className="sr-only">Explorer</h1>
        <Crumbs crumbs={crumbs} />
        <div className="flex-1" />
        <ExplorerOptions
          artifactsOnly={artifactsOnly}
          onArtifactsOnly={setArtifactsOnly}
          colorBy={colorBy}
          onColorBy={setColorBy}
        />
      </div>
      {children.isError && <MissingFolder message={children.error.message} />}
      {children.isPending && <SectionPending label="Reading the folder" />}
      {children.isSuccess && (
        <div className="grid grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)] items-start gap-4 max-xl:grid-cols-1">
          <Card className="p-3">
            <Treemap
              entries={entries}
              label={`Treemap of the folders in ${here} by size`}
              colorBy={colorBy}
              activeNode={entries[active]?.node ?? null}
              onOpen={open}
            />
            <div className="mt-3 flex flex-wrap items-center gap-3 text-xs text-muted-foreground">
              <TreemapKey colorBy={colorBy} entries={entries} />
            </div>
          </Card>
          <Card className="overflow-hidden p-0">
            <ExplorerList
              entries={entries}
              active={active}
              onActive={setActive}
              onOpen={open}
              onUp={up}
            />
            <p className="border-t px-4 py-3 text-xs text-muted-foreground">
              <Kbd>Up</Kbd> <Kbd>Down</Kbd> move, <Kbd>Enter</Kbd> open, <Kbd>Backspace</Kbd> up a
              level
            </p>
          </Card>
        </div>
      )}
    </div>
  )
}
