import { useNavigate, useSearch } from '@tanstack/react-router'
import { useState } from 'react'

import { ViewHead } from '@/components/ViewHead'
import { SectionPending } from '@/features/shell/NoScan'

import { useAppsRun } from './apps-run'
import { AppsProgress, NoApp } from './AppsProgress'
import { AppTable } from './AppTable'
import { DEFAULT_APP_FILTER, appRows, filterApps, type AppRow } from './filters'
import { OrphanLeftovers } from './OrphanLeftovers'
import { PlanPanel } from './PlanPanel'

/** The installed apps with their sizes, and the uninstall plan of the open app. */
export function Apps() {
  const run = useAppsRun().data
  const [filter, setFilter] = useState(DEFAULT_APP_FILTER)
  // While the first read measures the apps, each size moves its row to its place.
  const [measured, setMeasured] = useState(false)
  const { path } = useSearch({ from: '/apps' })
  const navigate = useNavigate({ from: '/apps' })
  const onOpen = (app: AppRow) => void navigate({ search: { path: app.path } })
  if (run === undefined || run === null) {
    return <SectionPending label="Reading the installed apps" />
  }
  const { apps } = run
  if (run.ended !== null && !measured) {
    setMeasured(true)
  }
  const open = apps.find((app) => app.path === path)
  // Only macOS has bundles, and the report reads macOS folders only.
  const macos = apps.some((app) => app.source === 'bundle' || app.source === 'brew')
  return (
    <section aria-labelledby="apps-h" className="grid content-start gap-4">
      <ViewHead id="apps-h" title="Apps">
        Installed apps and the files they leave behind. Open an app to see its uninstall plan.
        dclean moves the app and the leftovers you pick to the Trash, and never removes a system
        app.
      </ViewHead>
      <AppsProgress run={run} onShowIncomplete={() => setFilter({ ...filter, incomplete: true })} />
      {/* The list keeps the width the user drags it to; the plan takes the rest. */}
      <div className="flex items-start gap-4 compact:flex-col">
        <div className="w-[55%] max-w-[75%] min-w-80 resize-x overflow-auto compact:w-full compact:max-w-none compact:resize-none">
          <AppTable
            apps={filterApps(appRows(apps, run.sizes), filter)}
            measured={run.ended !== null}
            keepKey={measured ? JSON.stringify(filter) : null}
            filter={filter}
            onFilter={setFilter}
            current={open?.path ?? null}
            onOpen={onOpen}
          />
        </div>
        {/* Below the wide step the plan is a drawer, so "Pick an app" would only push the page down. */}
        <div className={`min-w-0 flex-1 compact:w-full ${apps.length > 0 ? 'compact:hidden' : ''}`}>
          {open === undefined ? (
            <NoApp found={apps.length > 0 || run.ended === null} />
          ) : (
            <PlanPanel
              key={open.id}
              app={open}
              onClose={() => void navigate({ search: { path: undefined } })}
            />
          )}
        </div>
      </div>
      {macos && <OrphanLeftovers />}
    </section>
  )
}
