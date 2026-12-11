// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
  RouterProvider,
} from '@tanstack/react-router'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, it } from 'vitest'

import { Tabs } from './Tabs'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

it('keeps a tab current while its page changes the URL search', async () => {
  const rootRoute = createRootRoute({
    component: () => (
      <>
        <Tabs />
        <Outlet />
      </>
    ),
  })
  const routeTree = rootRoute.addChildren([
    createRoute({
      getParentRoute: () => rootRoute,
      path: '/',
      staticData: {
        section: { id: 'overview', label: 'Overview', order: 1, docs: 'guides/desktop/' },
      },
    }),
    createRoute({
      getParentRoute: () => rootRoute,
      path: '/explorer',
      staticData: {
        section: { id: 'explorer', label: 'Explorer', order: 2, docs: 'guides/desktop/' },
      },
      validateSearch: (search: Record<string, unknown>) => ({
        path: typeof search.path === 'string' ? search.path : '',
      }),
    }),
  ])
  const router = createRouter({
    routeTree,
    history: createMemoryHistory({ initialEntries: ['/explorer?path=/tmp'] }),
  })
  const container = document.createElement('div')
  document.body.append(container)
  const root = createRoot(container)

  await act(async () => {
    root.render(
      <QueryClientProvider client={new QueryClient()}>
        <RouterProvider router={router} />
      </QueryClientProvider>,
    )
    await router.load()
  })

  const current = [...container.querySelectorAll('nav a[aria-current="page"]')]
  expect(current.map((link) => link.textContent)).toEqual(['Explorer'])

  act(() => root.unmount())
  container.remove()
})
