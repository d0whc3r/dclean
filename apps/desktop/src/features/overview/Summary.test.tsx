import type { ReactNode } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it, vi } from 'vitest'

import { Summary } from './Summary'

vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, className, to }: { children: ReactNode; className?: string; to: string }) => (
    <a href={to} className={className}>
      {children}
    </a>
  ),
}))

describe('Summary', () => {
  it('shows live in-progress reclaiming and separates freed vs Trash pending emptying', () => {
    const html = renderToStaticMarkup(
      <Summary
        artifactBytes={2 * 1024 ** 3}
        cacheBytes={1024 ** 3}
        folders={3}
        activeJobs={2}
        reclaimingBytes={512 * 1024 ** 2}
        freedBytes={256 * 1024 ** 2}
        trashedBytes={128 * 1024 ** 2}
      />,
    )

    expect(html).toContain('3.0')
    expect(html).toContain('GiB')
    expect(html).toContain('Reclaiming')
    expect(html).toContain('512.0 MiB')
    expect(html).toContain('2 jobs in progress')
    expect(html).toContain('Freed')
    expect(html).toContain('256.0 MiB')
    expect(html).toContain('this session')
    expect(html).toContain('Moved')
    expect(html).toContain('128.0 MiB')
    expect(html).toContain('to the Trash')
  })

  it('omits the live status block when nothing is active, freed, or trashed', () => {
    const html = renderToStaticMarkup(
      <Summary artifactBytes={1024 ** 2} cacheBytes={0} folders={1} />,
    )

    expect(html).not.toContain('role="status"')
  })

  it('counts the Trash in the total and names it apart, with an Empty Trash button', () => {
    const html = renderToStaticMarkup(
      <Summary
        artifactBytes={1024 ** 3}
        cacheBytes={1024 ** 3}
        folders={2}
        trash={{ bytes: 1024 ** 3, items: 4, accessible: true, dirs: ['/home/u/.Trash'] }}
      />,
    )

    expect(html).toContain('3.0')
    expect(html).toContain('in the Trash')
    expect(html).toContain('Empty Trash')
  })
})
