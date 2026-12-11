// @vitest-environment happy-dom
import { QueryClient } from '@tanstack/react-query'
import { createRouter } from '@tanstack/react-router'
import { expect, it } from 'vitest'

import { routeTree } from '@/routeTree.gen'

import { DOCS_URL, sectionsOf } from './sections'

const PAGES_DIR = '../../../../docs/src/content/docs/'
// The pages of the docs site, as `guides/rules/` for guides/rules.md.
const pages = new Set(
  Object.keys(import.meta.glob('../../../../docs/src/content/docs/**/*.{md,mdx}')).map(
    (file) => `${file.slice(PAGES_DIR.length).replace(/\.mdx?$/u, '')}/`,
  ),
)

it('links each tab to a guide page that the docs site has', () => {
  const router = createRouter({ routeTree, context: { queryClient: new QueryClient() } })
  const sections = sectionsOf(router)
  expect(sections.length).toBeGreaterThan(0)
  for (const { id, docs } of sections) {
    expect(new URL(docs, DOCS_URL).href.startsWith(DOCS_URL), id).toBe(true)
    expect(pages.has(docs), `${id}: ${docs}`).toBe(true)
  }
})
