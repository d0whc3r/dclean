import { createContext, useCallback, useContext, useState } from 'react'

/**
 * The width steps of the whole app, measured on the main content. The shell writes the step to
 * `data-step`, which the `compact:` (medium or narrow) and `narrow:` variants of `index.css` read.
 */
export type WidthStep = 'wide' | 'medium' | 'narrow'

/** The smallest width of the main content, in pixels, of each step above narrow. */
export const STEP_MIN_WIDTH = { wide: 1200, medium: 880 } as const

export function widthStep(width: number): WidthStep {
  if (width >= STEP_MIN_WIDTH.wide) {
    return 'wide'
  }
  return width >= STEP_MIN_WIDTH.medium ? 'medium' : 'narrow'
}

export const WidthStepContext = createContext<WidthStep>('wide')

/** The width step of the main content. */
export function useWidthStep(): WidthStep {
  return useContext(WidthStepContext)
}

/** The width step of the element that gets `ref`, measured when it mounts and on each resize. */
export function useMeasuredStep() {
  const [step, setStep] = useState<WidthStep>(() => widthStep(window.innerWidth))
  const ref = useCallback((node: HTMLElement | null) => {
    if (node === null) {
      return
    }
    const observer = new ResizeObserver(() => setStep(widthStep(node.offsetWidth)))
    observer.observe(node)
    return () => observer.disconnect()
  }, [])
  return { step, ref }
}
