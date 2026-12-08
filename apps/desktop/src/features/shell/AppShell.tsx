import { Toaster } from '@dclean/ui/components/sonner'
import { TooltipProvider } from '@dclean/ui/components/tooltip'
import { useEffect } from 'react'

import { Shell } from './Shell'
import { offerUpdate } from './update'

const TOAST_MS = 6000

/** The root layout: the providers, the top bar, the tabs, and the current section. */
export function AppShell() {
  // After the mount of the Toaster, which drops a toast sent before it listens.
  useEffect(() => {
    void offerUpdate()
  }, [])
  return (
    <TooltipProvider delay={400}>
      <Shell />
      <Toaster position="bottom-center" duration={TOAST_MS} />
    </TooltipProvider>
  )
}
