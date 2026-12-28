import type { TreeEntry } from '@dclean/api'
import { useRef, useState } from 'react'

import { selectable, selectedFindings, type EntryInfo } from './findings'
import type { MenuAnchor } from './menu-anchor'
import { useEntryActions } from './use-entry-actions'

/**
 * The state of one folder of the Explorer: the current row, the selected rows and their findings,
 * the open menu, and the actions.
 */
export function useExplorerFolder({
  entries,
  gone,
  readOnly,
  infoOf,
  onOpen,
}: {
  entries: TreeEntry[]
  /** The names of the entries that left the folder: no action reaches them. */
  gone: ReadonlySet<string>
  readOnly: boolean
  infoOf: (entry: TreeEntry) => EntryInfo
  onOpen: (entry: TreeEntry) => void
}) {
  const [active, setActive] = useState(0)
  const [selected, setSelected] = useState<ReadonlySet<number>>(() => new Set())
  const [menu, setMenu] = useState<{ node: number; anchor: MenuAnchor } | null>(null)
  // The menu gives the focus back to where it was opened from.
  const returnFocus = useRef<HTMLElement | null>(null)
  const clear = () => setSelected(new Set())
  // As Cleanup does: a row whose findings did not all queue stays selected.
  const deselect = (paths: string[]) => {
    const done = new Set(paths)
    setSelected((prev) => {
      const next = new Set(prev)
      for (const entry of entries) {
        if (selectedFindings([infoOf(entry)]).every((candidate) => done.has(candidate.path))) {
          next.delete(entry.node)
        }
      }
      return next
    })
  }
  const { actionsOf, editor, dialog, candidates } = useEntryActions({
    readOnly,
    onOpen: (info) => onOpen(info.entry),
    onDone: deselect,
  })

  // A row without a finding that a bulk selection takes cannot be selected, also by the keyboard.
  const toggle = (entry: TreeEntry) => {
    if (readOnly || !selectable(infoOf(entry))) {
      return
    }
    setSelected((prev) => {
      const next = new Set(prev)
      if (!next.delete(entry.node)) {
        next.add(entry.node)
      }
      return next
    })
  }
  const openMenu = (entry: TreeEntry, anchor: MenuAnchor) => {
    returnFocus.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null
    setMenu({ node: entry.node, anchor })
  }
  const live = entries.filter((entry) => !gone.has(entry.name))
  const menuEntry = live.find((entry) => entry.node === menu?.node)
  const row = entries[active]
  const current = row === undefined || gone.has(row.name) ? undefined : row
  const picked = readOnly
    ? []
    : selectedFindings(
        live.filter((entry) => selected.has(entry.node)).map((entry) => infoOf(entry)),
      )

  return {
    active,
    setActive,
    current,
    currentInfo: current === undefined ? null : infoOf(current),
    selected,
    toggle,
    clear,
    picked,
    menu: menuEntry === undefined || menu === null ? null : { info: infoOf(menuEntry), ...menu },
    openMenu,
    closeMenu: () => setMenu(null),
    returnFocus,
    actionsOf,
    editor,
    dialog,
    candidates,
  }
}
