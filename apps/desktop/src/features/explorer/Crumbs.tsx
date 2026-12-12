import type { PathCrumb } from '@dclean/api'
import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { ChevronRight } from 'lucide-react'
import { Fragment } from 'react'

import { useStartScan } from '@/lib/scan-actions'
import { stateQuery } from '@/lib/section-queries'

import { parentFolders } from './entry-link'

/**
 * The path of the folder. A click on a folder above notes a new visit with `onCrumb`. For a scan
 * of this machine, the folders above the scan root come first, and a click on one scans it and
 * opens its root: that scan copies the tree of this scan instead of reading it again.
 */
export function Crumbs({
  crumbs,
  onCrumb,
}: {
  crumbs: PathCrumb[]
  onCrumb: (node: number) => void
}) {
  const state = useQuery(stateQuery).data
  const scan = useStartScan()
  const navigate = useNavigate({ from: '/explorer' })
  const root = crumbs[0]?.name ?? ''
  const local = state?.imported == null && state?.scanning === false
  const split = parentFolders(root)
  const parents = local ? split.parents : []
  const widen = (path: string) => {
    scan.mutate(path)
    void navigate({ search: {} })
  }
  return (
    <nav aria-label="Path" className="flex min-w-0 flex-wrap items-center gap-1">
      {parents.map((parent) => (
        <Fragment key={parent.path}>
          <button
            type="button"
            title={`Scan ${parent.path}. A scan from the last 10 minutes is reused if its folder did not change.`}
            onClick={() => widen(parent.path)}
            className="cursor-pointer rounded-sm border-0 bg-transparent p-0 measured text-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
          >
            {parent.name}
          </button>
          <ChevronRight aria-hidden="true" className="size-3 text-muted-foreground" />
        </Fragment>
      ))}
      {crumbs.map((crumb, index) => {
        // After the folders above it, the root shows only its own name.
        const name = index === 0 && parents.length > 0 ? split.name : crumb.name
        return (
          <Fragment key={crumb.node}>
            {index > 0 && (
              <ChevronRight aria-hidden="true" className="size-3 text-muted-foreground" />
            )}
            {index === crumbs.length - 1 ? (
              <span aria-current="page" className="measured">
                {name}
              </span>
            ) : (
              <Link
                to="/explorer"
                search={{ node: crumb.node }}
                onClick={() => onCrumb(crumb.node)}
                className="measured text-muted-foreground no-underline hover:text-foreground"
              >
                {name}
              </Link>
            )}
          </Fragment>
        )
      })}
    </nav>
  )
}
