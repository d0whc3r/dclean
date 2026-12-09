import { Button } from '@dclean/ui/components/button'
import { useQuery } from '@tanstack/react-query'
import { Outlet } from '@tanstack/react-router'

import { useJobEvents } from '@/lib/job-queries'
import { useScanEvents } from '@/lib/scan-events'
import { stateQuery } from '@/lib/section-queries'

import { useGuiLink } from './gui-link'
import { Tabs } from './Tabs'
import { TopBar } from './TopBar'
import { Unreachable } from './Unreachable'

/** The top bar, the tabs, and the current section, or the page that says dclean does not answer. */
export function Shell() {
  const state = useQuery(stateQuery)
  const progress = useScanEvents()
  useGuiLink()
  useJobEvents()

  if (state.isError) {
    return (
      <Unreachable error={state.error}>
        <Button variant="default" disabled={state.isFetching} onClick={() => void state.refetch()}>
          {state.isFetching ? 'Trying again' : 'Try again'}
        </Button>
      </Unreachable>
    )
  }
  if (state.data === undefined) {
    return (
      <p role="status" className="p-6 text-muted-foreground">
        Connecting to dclean
      </p>
    )
  }
  return (
    <div className="grid min-h-dvh grid-cols-[minmax(0,1fr)] grid-rows-[auto_1fr]">
      <div className="sticky top-0 z-40">
        <TopBar state={state.data} progress={progress} />
        <Tabs />
      </div>
      <main className="min-w-0 p-6 narrow:p-4">
        <Outlet />
      </main>
    </div>
  )
}
