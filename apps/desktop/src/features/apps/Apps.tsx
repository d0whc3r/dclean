import type { InstalledApp } from '@dclean/api'
import { useQuery } from '@tanstack/react-query'
import { useNavigate, useSearch } from '@tanstack/react-router'

import { ViewHead } from '@/components/ViewHead'
import { SectionPending } from '@/features/shell/NoScan'
import { throwWhenEmpty } from '@/lib/section-queries'

import { AppTable, NoApp } from './AppTable'
import { PlanPanel } from './PlanPanel'
import { appsQuery } from './queries'

/** The installed apps, and the uninstall plan of the open app. */
export function Apps() {
  const apps = useQuery({ ...appsQuery, throwOnError: throwWhenEmpty }).data
  const { path } = useSearch({ from: '/apps' })
  const navigate = useNavigate({ from: '/apps' })
  const onOpen = (app: InstalledApp) => void navigate({ search: { path: app.path } })
  if (apps === undefined) {
    return <SectionPending label="Reading the installed apps" />
  }
  const open = apps.find((app) => app.path === path)
  return (
    <section aria-labelledby="apps-h" className="grid content-start gap-4">
      <ViewHead id="apps-h" title="Apps">
        Installed apps and the files they leave behind. Open an app to see its uninstall plan.
        dclean moves the app and the leftovers you pick to the Trash.
      </ViewHead>
      <div className="grid grid-cols-[minmax(0,1fr)_minmax(0,1.4fr)] items-start gap-4 max-xl:grid-cols-1">
        <AppTable apps={apps} current={open?.path ?? null} onOpen={onOpen} />
        {open === undefined ? (
          <NoApp found={apps.length > 0} />
        ) : (
          <PlanPanel key={open.id} app={open} />
        )}
      </div>
    </section>
  )
}
