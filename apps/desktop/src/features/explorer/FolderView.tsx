import type { TreeEntry } from '@dclean/api'
import { Card } from '@dclean/ui/components/card'

import { ExplorerDetails } from './ExplorerDetails'
import { ExplorerList } from './ExplorerList'
import { ExplorerMenu } from './ExplorerMenu'
import { TreemapKey } from './ExplorerParts'
import { ExplorerSelection } from './ExplorerSelection'
import type { EntryInfo } from './findings'
import { Treemap } from './Treemap'
import { useExplorerFolder } from './use-explorer-folder'

/**
 * The treemap, the list, and the details of a folder with entries, with the menu of an entry and
 * the selection bar of the selected rows.
 */
export function FolderView({
  entries,
  gone,
  here,
  mode,
  readOnly,
  infoOf,
  onOpen,
  tiles,
}: {
  entries: TreeEntry[]
  /** The names of the entries that left the folder and keep their row in the list. */
  gone: ReadonlySet<string>
  here: string
  mode: Parameters<typeof Treemap>[0]['mode']
  readOnly: boolean
  infoOf: (entry: TreeEntry) => EntryInfo
  onOpen: (entry: TreeEntry) => void
  /** The depth of the treemap, the tile that takes the focus, and the keyboard moves in and out. */
  tiles: {
    depth: number
    focusNode: number | null
    onFocused: () => void
    onEnter: (entry: TreeEntry) => void
    onUp: () => void
  }
}) {
  const folder = useExplorerFolder({ entries, gone, readOnly, infoOf, onOpen })
  const { current, currentInfo, menu, actionsOf } = folder
  const live = entries.filter((entry) => !gone.has(entry.name))

  return (
    <>
      <div className="grid grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)] items-start gap-4 compact:grid-cols-1">
        <div className="grid gap-4">
          <Card className="p-3">
            <Treemap
              entries={live}
              label={`Treemap of the folders in ${here} by ${mode.area === 'files' ? 'file count' : 'size'}`}
              mode={mode}
              {...tiles}
              activeNode={current?.node ?? null}
              onOpen={onOpen}
              onMenu={folder.openMenu}
            />
            <div className="mt-3 flex flex-wrap items-center gap-3 text-xs text-muted-foreground">
              <TreemapKey mode={mode} entries={live} />
            </div>
          </Card>
          {currentInfo !== null && (
            <ExplorerDetails
              info={currentInfo}
              actions={actionsOf(currentInfo)}
              readOnly={readOnly}
            />
          )}
        </div>
        <Card className="overflow-hidden p-0">
          <ExplorerList
            entries={entries}
            gone={gone}
            active={folder.active}
            onActive={folder.setActive}
            onOpen={onOpen}
            infoOf={infoOf}
            selected={folder.selected}
            onToggle={folder.toggle}
            onMenu={folder.openMenu}
            readOnly={readOnly}
          />
        </Card>
      </div>
      <ExplorerMenu
        name={menu?.info.entry.name ?? ''}
        actions={menu === null ? [] : actionsOf(menu.info)}
        anchor={menu?.anchor ?? null}
        returnFocus={folder.returnFocus}
        onClose={folder.closeMenu}
      />
      <ExplorerSelection items={folder.picked} actions={folder.candidates} onClear={folder.clear} />
      {folder.editor}
      {folder.dialog}
    </>
  )
}
