import { useSyncExternalStore } from 'react'

import { DEFAULT_FILTERS, type Filters } from './filters'

/**
 * The filters and the selection of the cleanup section. They live outside the components, so the
 * GUI link of the MCP tools can read and change them from any tab.
 */
interface CleanupView {
  filters: Filters
  selected: ReadonlySet<string>
}

let view: CleanupView = { filters: DEFAULT_FILTERS, selected: new Set() }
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

export function getFilters(): Filters {
  return view.filters
}

export function setFilters(filters: Filters): void {
  update({ ...view, filters })
}

export function getSelected(): ReadonlySet<string> {
  return view.selected
}

export function setSelected(change: (prev: ReadonlySet<string>) => ReadonlySet<string>): void {
  update({ ...view, selected: change(view.selected) })
}

export function useFilters(): Filters {
  return useSyncExternalStore(subscribe, () => view.filters)
}

export function useSelected(): ReadonlySet<string> {
  return useSyncExternalStore(subscribe, () => view.selected)
}
