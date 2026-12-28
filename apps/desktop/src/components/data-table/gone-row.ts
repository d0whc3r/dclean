import { expect } from 'vitest'

/** The tests of the tables: checks on a row that left the data and keeps its place. */

const CONTROLS = 'button, a, [role="checkbox"]'

/** The table row that shows `text`. */
export function rowWith(text: string): HTMLElement {
  const found = [...document.querySelectorAll<HTMLElement>('[role="row"], tbody tr')].find((row) =>
    row.textContent.includes(text),
  )
  if (found === undefined) {
    throw new Error(`no row ${text}`)
  }
  return found
}

/** The place of the row that shows `text`. */
export function placeOf(text: string): number {
  return [...document.querySelectorAll('[role="row"], tbody tr')].indexOf(rowWith(text))
}

/** `row` is disabled: a user reaches none of its controls, and `note` says what happened. */
export function expectGone(row: HTMLElement, note: string) {
  expect(row.getAttribute('aria-disabled')).toBe('true')
  expect(row.textContent).toContain(note)
  const controls = [...row.querySelectorAll(CONTROLS)]
  expect(controls.length).toBeGreaterThan(0)
  expect(controls.filter((control) => control.closest('[inert]') === null)).toEqual([])
}

export function expectLive(row: HTMLElement) {
  expect(row.getAttribute('aria-disabled')).toBeNull()
  expect(row.querySelector('[inert]')).toBeNull()
}
