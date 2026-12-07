import { Toaster } from '@dclean/ui/components/sonner'
import { TooltipProvider } from '@dclean/ui/components/tooltip'

import { Shell } from './Shell'

const TOAST_MS = 6000

/** The root layout: the providers, the top bar, the tabs, and the current section. */
export function AppShell() {
  return (
    <TooltipProvider delay={400}>
      <Shell />
      <Toaster position="bottom-center" duration={TOAST_MS} />
    </TooltipProvider>
  )
}
