import type { FolderEntry, TreeEntry } from '@dclean/api'
import { Link, useNavigate } from '@tanstack/react-router'
import { ChevronRight } from 'lucide-react'
import { Fragment } from 'react'

import { SectionPending } from '@/features/shell/NoScan'

import { ExplorerFolder, MissingFolder } from './ExplorerFolder'
import { useKeptEntries } from './kept-entries'
import { useEntryInfo, useLiveFolder } from './queries'

/** Each folder from `/` to `path`, with its name and its path. */
function liveCrumbs(path: string): { name: string; path: string }[] {
  const parts = path.split('/').filter((part) => part !== '')
  return [
    { name: '/', path: '/' },
    ...parts.map((name, index) => ({ name, path: `/${parts.slice(0, index + 1).join('/')}` })),
  ]
}

// ponytail: a live child takes its index as its node, the key of the rows and the treemap within
// one folder; give FolderEntry a node if the live view ever spans more than one folder.
function asTreeEntry(entry: FolderEntry, node: number): TreeEntry {
  return {
    node,
    name: entry.name,
    size: entry.size,
    is_dir: entry.is_dir,
    descendants: entry.is_dir ? 1 : 0,
    cleanable_bytes: 0,
    ecosystem: null,
    files: 0,
    newest_mtime: null,
  }
}

/**
 * A folder outside the last scan, such as a tool cache, read from disk now: the same list,
 * treemap, and actions as a folder of the scan, with each subfolder opened by its path.
 */
export function LiveFolder({ path }: { path: string }) {
  const navigate = useNavigate({ from: '/explorer' })
  const folder = useLiveFolder(path)
  const kept = useKeptEntries(folder, path)
  const live = kept.rows
  const entries = live.map((entry, node) => asTreeEntry(entry, node))
  const pathOf = (entry: TreeEntry) => live[entry.node]?.path ?? `${path}/${entry.name}`
  const infoOf = useEntryInfo(pathOf, false)
  const crumbs = liveCrumbs(path)
  const go = (to: string) => void navigate({ search: { path: to } })
  const open = (entry: TreeEntry) => {
    if (entry.is_dir) {
      go(pathOf(entry))
    }
  }
  const up = () => {
    const parent = crumbs.at(-2)
    if (parent !== undefined) {
      go(parent.path)
    }
  }

  return (
    <div className="grid gap-4">
      <div className="grid gap-1">
        <h1 className="sr-only">Explorer</h1>
        <nav aria-label="Path" className="flex min-w-0 flex-wrap items-center gap-1">
          {crumbs.map((crumb, index) => (
            <Fragment key={crumb.path}>
              {index > 1 && (
                <ChevronRight aria-hidden="true" className="size-3 text-muted-foreground" />
              )}
              {index === crumbs.length - 1 ? (
                <span aria-current="page" className="measured">
                  {crumb.name}
                </span>
              ) : (
                <Link
                  to="/explorer"
                  search={{ path: crumb.path }}
                  className="measured text-muted-foreground no-underline hover:text-foreground"
                >
                  {crumb.name}
                </Link>
              )}
            </Fragment>
          ))}
        </nav>
        <p role="note" className="text-sm text-muted-foreground">
          This folder is outside the last scan: dclean read it from disk now.
        </p>
      </div>
      {folder.isError && (
        <MissingFolder title="This folder cannot be read" message={folder.error.message} />
      )}
      {folder.isPending && <SectionPending label="Reading the folder" />}
      {folder.isSuccess && (
        <ExplorerFolder
          key={path}
          entries={entries}
          gone={kept.gone}
          here={crumbs.at(-1)?.name ?? path}
          // A live child has no file count, mtime, or finding, so the tiles show the size only.
          mode={{ area: 'size', color: 'eco' }}
          readOnly={false}
          infoOf={infoOf}
          onOpen={open}
          onUp={up}
          // A live child has no node of the scan, so the treemap shows one level.
          tiles={{ depth: 1, focusNode: null, onFocused: () => {}, onEnter: open, onUp: up }}
        />
      )}
    </div>
  )
}
