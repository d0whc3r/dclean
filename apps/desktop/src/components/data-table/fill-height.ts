import { useLayoutEffect } from 'react'

/** The smallest height of a table scroll box; below it, the page scrolls instead. */
export const MIN_TABLE_HEIGHT = 288

interface Space {
  /** The height of the window. */
  viewport: number
  /** The distance from the top of the page to the top of the scroll box. */
  top: number
  /** The height of the page content below the scroll box, with the bottom padding. */
  below: number
}

/** The largest height of a scroll box that keeps the whole page inside the window. */
export function fillHeight({ viewport, top, below }: Space): number {
  return Math.max(MIN_TABLE_HEIGHT, Math.floor(viewport - top - below))
}

function bottomSpace(element: HTMLElement): number {
  const style = getComputedStyle(element)
  // Computed lengths end in `px`, which `Number` reads as NaN.
  // oxlint-disable-next-line unicorn/prefer-number-coercion
  return Number.parseFloat(style.paddingBottom) + Number.parseFloat(style.borderBottomWidth)
}

/** The height of what the page shows below `element`, up to the end of `main`. */
function spaceBelow(element: HTMLElement): number {
  let below = 0
  let node = element
  while (node.parentElement !== null && node.tagName !== 'MAIN') {
    const bottom = node.getBoundingClientRect().bottom
    let end = bottom
    // Computed lengths end in `px`, which `Number` reads as NaN; `normal` reads as NaN too.
    // oxlint-disable-next-line unicorn/prefer-number-coercion
    const gap = Number.parseFloat(getComputedStyle(node.parentElement).rowGap) || 0
    for (let sibling = node.nextElementSibling; sibling !== null;) {
      const box = sibling.getBoundingClientRect()
      if (box.height > 0 && getComputedStyle(sibling).position === 'sticky') {
        // A sticky bar, such as a selection bar, reports where it sticks, over the box: it takes
        // its height and its gap below the content before it.
        end += gap + box.height
      } else if (box.height > 0 && box.top >= bottom - 1) {
        // A sibling beside the box, such as the other column of a row, is not below it.
        end = Math.max(end, box.bottom)
      }
      sibling = sibling.nextElementSibling
    }
    node = node.parentElement
    below += end - bottom + bottomSpace(node)
  }
  return below
}

/**
 * Caps the height of the scroll box of a table at the space left in the window, so the page does not
 * scroll and the table grows with the window. It runs again when the window or the page changes size.
 */
export function useFillHeight(scrollElement: () => HTMLElement | null) {
  useLayoutEffect(() => {
    const element = scrollElement()
    if (element === null) {
      return
    }
    const fit = () => {
      const height = `${fillHeight({
        viewport: window.innerHeight,
        top: element.getBoundingClientRect().top + window.scrollY,
        below: spaceBelow(element),
      })}px`
      if (element.style.maxHeight !== height) {
        element.style.maxHeight = height
      }
    }
    fit()
    const observer = new ResizeObserver(fit)
    // The shell stretches main to the viewport even when a selection bar disappears.
    const main = element.closest('main') ?? document.body
    observer.observe(main)
    const content = element.closest('main > *')
    if (content !== null) {
      observer.observe(content)
    }
    window.addEventListener('resize', fit)
    return () => {
      observer.disconnect()
      window.removeEventListener('resize', fit)
    }
  }, [scrollElement])
}
