import { useState } from 'react'

/** The rows of a list, with the ones that left the data still in their place. */
export interface KeptRows<T> {
  /** The live rows and the gone ones, in the order that the user first saw. */
  rows: readonly T[]
  /** The ids of the rows that left the data: they show, and nothing acts on them. */
  gone: ReadonlySet<string>
  /** Each row as the user first saw it. A sort or a filter reads it, so a new size moves no row. */
  first: ReadonlyMap<string, T>
}

/** The list as the data has it, with nothing kept. */
export function startRows<T>(rows: readonly T[], idOf: (row: T) => string): KeptRows<T> {
  return {
    rows: [...rows],
    gone: new Set(),
    first: new Map(rows.map((row) => [idOf(row), row])),
  }
}

/** `kept` after a read of the data: each known row keeps its place, and a new row goes last. */
export function nextRows<T>(
  kept: KeptRows<T>,
  rows: readonly T[],
  idOf: (row: T) => string,
): KeptRows<T> {
  const live = new Map(rows.map((row) => [idOf(row), row]))
  const known = kept.rows.map((row) => live.get(idOf(row)) ?? row)
  const added = rows.filter((row) => !kept.first.has(idOf(row)))
  return {
    rows: [...known, ...added],
    gone: new Set(known.map((row) => idOf(row)).filter((id) => !live.has(id))),
    first: new Map([...kept.first, ...added.map((row) => [idOf(row), row] as const)]),
  }
}

/** The number of `rows` that did not leave the data. */
export function countLive(rows: readonly { id: string }[], gone: ReadonlySet<string>): number {
  return rows.filter((row) => !gone.has(row.id)).length
}

function sameRows<T>(a: readonly T[], b: readonly T[]): boolean {
  return a === b || (a.length === b.length && a.every((row, index) => row === b[index]))
}

const NONE: ReadonlySet<string> = new Set()
const NO_FIRST: ReadonlyMap<string, never> = new Map<string, never>()

/**
 * Keeps each row in its place while the data changes under it, so a click never lands on a row
 * that moved up. A row that leaves the data stays as a gone row until `resetKey` changes, such as
 * for a new sort, a new filter, or a new scan, or until the view closes. A null key keeps nothing.
 */
export function useKeptRows<T>(
  rows: readonly T[],
  idOf: (row: T) => string,
  resetKey: string | null,
): KeptRows<T> {
  const [state, setState] = useState(() => ({ rows, resetKey, kept: startRows(rows, idOf) }))
  if (resetKey === null) {
    if (state.resetKey !== null) {
      setState({ ...state, resetKey })
    }
    return { rows, gone: NONE, first: NO_FIRST }
  }
  if (state.resetKey === resetKey && sameRows(state.rows, rows)) {
    return state.kept
  }
  const kept =
    state.resetKey === resetKey ? nextRows(state.kept, rows, idOf) : startRows(rows, idOf)
  // A set during the render, as React documents for state that follows a prop.
  setState({ rows, resetKey, kept })
  return kept
}
