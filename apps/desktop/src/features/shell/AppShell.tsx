import { Toaster } from '@dclean/ui/components/sonner'
import { TooltipProvider } from '@dclean/ui/components/tooltip'
import { useEffect } from 'react'

import { useMeasuredStep, WidthStepContext } from '@/lib/width-step'

import { Shell } from './Shell'
import { offerUpdate, watchUpdateMenu } from './update'

const TOAST_MS = 6000

/** The root layout: the providers, the top bar, the tabs, and the current section. */
export function AppShell() {
  // After the mount of the Toaster, which drops a toast sent before it listens.
  useEffect(() => {
    void offerUpdate()
    return watchUpdateMenu()
  }, [])
  // The main content takes the whole width of the window, so this box measures its width step.
  const width = useMeasuredStep()
  return (
    <TooltipProvider delay={400}>
      <WidthStepContext value={width.step}>
        <div ref={width.ref} data-step={width.step}>
          <Shell />
        </div>
      </WidthStepContext>
      <Toaster position="bottom-center" duration={TOAST_MS} />
    </TooltipProvider>
  )
}
