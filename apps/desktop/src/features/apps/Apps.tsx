import { useQuery } from '@tanstack/react-query'
import { useNavigate, useSearch } from '@tanstack/react-router'
import { useState } from 'react'

import { ViewHead } from '@/components/ViewHead'
import { SectionPending } from '@/features/shell/NoScan'
import { throwWhenEmpty } from '@/lib/section-queries'

import { AppTable, NoApp } from './AppTable'
import { DEFAULT_APP_FILTER, appRows, filterApps, type AppRow } from './filters'
import { PlanPanel } from './PlanPanel'
import { appSizesQuery, appsQuery } from './queries'

/** The installed apps with their sizes, and the uninstall plan of the open app. */
export function Apps() {
  const apps = useQuery({ ...appsQuery, throwOnError: throwWhenEmpty }).data
  const sizes = useQuery(appSizesQuery).data
  const [filter, setFilter] = useState(DEFAULT_APP_FILTER)
  const { path } = useSearch({ from: '/apps' })
  const navigate = useNavigate({ from: '/apps' })
  const onOpen = (app: AppRow) => void navigate({ search: { path: app.path } })
  if (apps === undefined) {
    return <SectionPending label="Reading the installed apps" />
  }
  const open = apps.find((app) => app.path === path)
  return (
    <section aria-labelledby="apps-h" className="grid content-start gap-4">
      <ViewHead id="apps-h" title="Apps">
        Installed apps and the files they leave behind. Open an app to see its uninstall plan.
        dclean moves the app and the leftovers you pick to the Trash, and never removes a system
        app.
      </ViewHead>
      {/* The list keeps the width the user drags it to; the plan takes the rest. */}
      <div className="flex items-start gap-4 max-xl:flex-col">
        <div className="w-[55%] max-w-[75%] min-w-80 resize-x overflow-auto max-xl:w-full max-xl:max-w-none max-xl:resize-none">
          <AppTable
            apps={filterApps(appRows(apps, sizes), filter)}
            measured={sizes !== undefined}
            filter={filter}
            onFilter={setFilter}
            current={open?.path ?? null}
            onOpen={onOpen}
          />
        </div>
        <div className="min-w-0 flex-1 max-xl:w-full">
          {open === undefined ? (
            <NoApp found={apps.length > 0} />
          ) : (
            <PlanPanel key={open.id} app={open} />
          )}
        </div>
      </div>
    </section>
  )
}
