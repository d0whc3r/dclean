import { functionalUpdate, type RowSelectionState, type Updater } from '@tanstack/react-table'
import { useSyncExternalStore } from 'react'

import { DEFAULT_FILTERS, type CleanupFilters } from './filters'

/**
 * The filter and selection state of the cleanup table, in the shapes of TanStack Table. It lives
 * outside the components, so the GUI link of the MCP tools can read and change it from any tab.
 */
interface CleanupView {
  filters: CleanupFilters
  rowSelection: RowSelectionState
}

let view: CleanupView = { filters: DEFAULT_FILTERS, rowSelection: {} }
const listeners = new Set<() => void>()

export function subscribe(listener: () => void): () => void {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

function update(next: CleanupView) {
  view = next
  for (const listener of listeners) {
    listener()
  }
}

export function getFilters(): CleanupFilters {
  return view.filters
}

export function setFilters(updater: Updater<CleanupFilters>): void {
  update({ ...view, filters: functionalUpdate(updater, view.filters) })
}

/** Puts back the default filters. */
export function clearFilters(): void {
  setFilters(DEFAULT_FILTERS)
}

export function getRowSelection(): RowSelectionState {
  return view.rowSelection
}

export function setRowSelection(updater: Updater<RowSelectionState>): void {
  update({ ...view, rowSelection: functionalUpdate(updater, view.rowSelection) })
}

export function useCleanupView(): CleanupView {
  return useSyncExternalStore(subscribe, () => view)
}

/** Takes `paths` out of the selection, such as the paths that a cleanup removed. */
export function deselect(paths: string[]): void {
  setRowSelection((prev) =>
    Object.fromEntries(Object.entries(prev).filter(([path]) => !paths.includes(path))),
  )
}
