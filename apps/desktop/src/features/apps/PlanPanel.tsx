import type { InstalledApp } from '@dclean/api'
import { Skeleton } from '@dclean/ui/components/skeleton'
import { useQuery } from '@tanstack/react-query'

import { Boundary } from '@/components/Failure'
import { SidePanel } from '@/components/SidePanel'
import { throwWhenEmpty } from '@/lib/section-queries'

import { PlanTable } from './PlanTable'
import { planQuery } from './queries'

function PlanBody({ app }: { app: InstalledApp }) {
  const plan = useQuery({ ...planQuery(app.id), throwOnError: throwWhenEmpty }).data
  return (
    <>
      <div>
        <h2 className="text-lg">{app.name}</h2>
        <p className="measured text-xs text-muted-foreground">
          {app.version === null ? app.id : `${app.id}, version ${app.version}`}
        </p>
      </div>
      {plan === undefined ? (
        <div className="grid gap-2" role="status" aria-label="Measuring the leftovers">
          <Skeleton className="h-9 w-full" />
          <Skeleton className="h-9 w-full" />
          <Skeleton className="h-9 w-full" />
        </div>
      ) : (
        <PlanTable
          app={app}
          items={plan.items}
          command={plan.command ?? null}
          running={plan.running}
          unreadableDirs={plan.unreadable_dirs}
        />
      )}
    </>
  )
}

/**
 * The dry run of the uninstall of `app`: the app and its leftovers, a selection, and Uninstall.
 * Below the wide step it is a drawer, which `onClose` closes.
 */
export function PlanPanel({ app, onClose }: { app: InstalledApp; onClose: () => void }) {
  return (
    <SidePanel title="Uninstall plan" open onClose={onClose} className="grid gap-4 p-4">
      <Boundary resetKey={app.id}>
        <PlanBody app={app} />
      </Boundary>
    </SidePanel>
  )
}
