// @vitest-environment happy-dom
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  Outlet,
  RouterProvider,
} from '@tanstack/react-router'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, it } from 'vitest'

import { NotFound } from './ErrorPages'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

it('shows the 404 page for a route that does not exist, with a way back', async () => {
  const rootRoute = createRootRoute({ component: Outlet, notFoundComponent: NotFound })
  const router = createRouter({
    routeTree: rootRoute,
    history: createMemoryHistory({ initialEntries: ['/nope'] }),
  })
  const container = document.createElement('div')
  document.body.append(container)
  const root = createRoot(container)

  await act(async () => {
    root.render(<RouterProvider router={router} />)
    await router.load()
  })

  const heading = container.querySelector('h1')
  expect(heading?.textContent).toBe('This page does not exist')
  expect(document.activeElement).toBe(heading)
  expect(container.textContent).toContain('/nope')
  expect(container.querySelector('a')?.textContent).toBe('Go to Overview')

  act(() => root.unmount())
  container.remove()
})
