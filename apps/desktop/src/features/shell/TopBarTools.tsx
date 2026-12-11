import type { AppState } from '@dclean/api'
import { buttonVariants } from '@dclean/ui/components/button'
import { BookOpen } from 'lucide-react'

import { DiskMeter } from './DiskMeter'
import { JobsPanel } from './JobsPanel'
import { DOCS_URL } from './sections'
import { ThemeSwitch } from './ThemeSwitch'

/** The tools at the end of the top bar: the disk, the jobs, the docs, and the theme. */
export function TopBarTools({ state }: { state: AppState }) {
  return (
    <>
      <DiskMeter state={state} />
      <JobsPanel />
      <a
        href={DOCS_URL}
        target="_blank"
        rel="noreferrer"
        className={buttonVariants({ variant: 'ghost', size: 'sm' })}
      >
        <BookOpen aria-hidden="true" />
        <span className="narrow:sr-only">Docs</span>
      </a>
      <ThemeSwitch />
    </>
  )
}
