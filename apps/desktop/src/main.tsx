import { sessionToken } from '@dclean/api'
import { QueryCache, QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createHashHistory, createRouter, RouterProvider } from '@tanstack/react-router'
import ReactDOM from 'react-dom/client'

import { SectionError } from './features/shell/ErrorPages'
import { SectionPending } from './features/shell/NoScan'
import { logOnce } from './lib/errors'
import { routeTree } from './routeTree.gen'

import './index.css'

// Take the token of `dclean web` out of the address bar before the router reads the URL.
if (!('__TAURI_INTERNALS__' in window)) {
  sessionToken()
}

// The data changes only after a scan or a cleanup, and both invalidate the queries they change.
// A section shows a failed read of its data; a failed read again of data on screen goes to the log.
const queryClient = new QueryClient({
  queryCache: new QueryCache({
    onError: (error, query) => {
      if (query.state.data !== undefined) {
        logOnce(error, `reading ${JSON.stringify(query.queryKey)} again failed`)
      }
    },
  }),
  defaultOptions: {
    queries: { staleTime: Number.POSITIVE_INFINITY, refetchOnWindowFocus: false, retry: 1 },
  },
})

// Hash history needs no index.html fallback, in Tauri or under `dclean web`.
const router = createRouter({
  routeTree,
  history: createHashHistory(),
  context: { queryClient },
  defaultErrorComponent: SectionError,
  defaultPendingComponent: SectionPending,
})

declare module '@tanstack/react-router' {
  interface Register {
    router: typeof router
  }
}

const root = document.getElementById('root')
if (root === null) {
  throw new Error('Missing application root element #root')
}

ReactDOM.createRoot(root).render(
  <QueryClientProvider client={queryClient}>
    <RouterProvider router={router} />
  </QueryClientProvider>,
)
