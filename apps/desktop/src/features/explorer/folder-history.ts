import { useEffect, useRef, useState } from 'react'

/**
 * The folders that the Explorer showed, in order, and the one it shows now, as in Finder. The URL
 * holds the current folder. `pending` is the folder of a move that the Explorer started and that
 * the URL does not show yet.
 */
export interface FolderHistory {
  nodes: number[]
  at: number
  pending?: number
}

/** A new visit of `node`: it drops the folders after the current one and adds `node`. */
export function visit(history: FolderHistory, node: number): FolderHistory {
  const { nodes, at } = history
  return nodes[at] === node ? history : { nodes: [...nodes.slice(0, at + 1), node], at: at + 1 }
}

/**
 * The history after a URL change that the Explorer did not start, such as the back button of the
 * browser. The folder just before or after the current one is a step back or forward; any other
 * folder is a new visit.
 */
export function follow(history: FolderHistory, node: number): FolderHistory {
  const { nodes, at } = history
  if (nodes[at - 1] === node) {
    return { nodes, at: at - 1 }
  }
  if (nodes[at + 1] === node) {
    return { nodes, at: at + 1 }
  }
  return visit(history, node)
}

/** The history once the URL shows `node`. */
export function sync(history: FolderHistory, node: number): FolderHistory {
  if (history.pending === node) {
    return { nodes: history.nodes, at: history.at }
  }
  if (history.pending === undefined && history.nodes[history.at] !== node) {
    return follow(history, node)
  }
  return history
}

function inField(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    (target.isContentEditable || target.closest('input, textarea, select') !== null)
  )
}

function onTile(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest('[data-node]') !== null
}

/**
 * The folder history of the Explorer for the current `node`, which is undefined while a link with
 * a path resolves. `visit` opens a folder as a new visit, and `record` notes a new visit that a
 * link makes. Back and Forward, also Alt+Left and Alt+Right, move in the list. Each move that the
 * Explorer starts calls `go` with the folder and whether the focus was on a treemap tile.
 */
export function useFolderHistory(
  node: number | undefined,
  go: (to: number, fromTile: boolean) => void,
) {
  const [history, setHistory] = useState<FolderHistory>(() =>
    node === undefined ? { nodes: [], at: -1 } : { nodes: [node], at: 0 },
  )
  const synced = node === undefined ? history : sync(history, node)
  if (synced !== history) {
    setHistory(synced)
  }
  const move = (next: FolderHistory, fromTile = false) => {
    const to = next.nodes[next.at]
    if (to !== undefined && next !== history) {
      setHistory({ ...next, pending: to })
      go(to, fromTile)
    }
  }
  const step = (delta: number, fromTile = false) => {
    if (history.nodes[history.at + delta] !== undefined) {
      move({ nodes: history.nodes, at: history.at + delta }, fromTile)
    }
  }

  // One listener for the life of the Explorer; it calls the latest `step`.
  const onKey = useRef<(event: KeyboardEvent) => void>(() => {})
  useEffect(() => {
    onKey.current = (event) => {
      if (!event.altKey || inField(event.target)) {
        return
      }
      if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
        event.preventDefault()
        step(event.key === 'ArrowLeft' ? -1 : 1, onTile(event.target))
      }
    }
  })
  useEffect(() => {
    const listener = (event: KeyboardEvent) => onKey.current(event)
    window.addEventListener('keydown', listener)
    return () => window.removeEventListener('keydown', listener)
  }, [])

  return {
    /** Back and Forward, or null when the list has no folder there. */
    back: history.at > 0 ? () => step(-1) : null,
    forward: history.at < history.nodes.length - 1 ? () => step(1) : null,
    visit: (to: number | undefined) => {
      if (to !== undefined) {
        move(visit(history, to))
      }
    },
    record: (to: number) => setHistory({ ...visit(history, to), pending: to }),
  }
}
