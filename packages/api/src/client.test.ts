// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import type { ReadyUpdate } from './update.ts'

async function freshClient() {
  vi.resetModules()
  const module = await import('./client.ts')
  return module.api
}

function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json' },
  })
}

describe('the HTTP transport', () => {
  const fetchMock = vi.fn<typeof fetch>()

  beforeEach(() => {
    sessionStorage.clear()
    window.history.replaceState(null, '', '/?token=secret#/cleanup')
    vi.stubGlobal('fetch', fetchMock)
  })

  afterEach(() => {
    fetchMock.mockReset()
    vi.unstubAllGlobals()
  })

  it('posts the arguments with the token of the page URL', async () => {
    fetchMock.mockResolvedValue(jsonResponse([{ node: 1, name: 'src' }]))
    const api = await freshClient()

    await expect(api.nodePath(1)).resolves.toEqual([{ node: 1, name: 'src' }])

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe('/api/node_path')
    expect(init?.method).toBe('POST')
    expect(init?.body).toBe('{"node":1}')
    expect(new Headers(init?.headers).get('Authorization')).toBe('Bearer secret')
    expect(window.location.search).toBe('')
    expect(window.location.hash).toBe('#/cleanup')
    expect(sessionStorage.getItem('dclean.token')).toBe('secret')
  })

  it('keeps the token of the session after a reload', async () => {
    sessionStorage.setItem('dclean.token', 'kept')
    window.history.replaceState(null, '', '/')
    fetchMock.mockResolvedValue(jsonResponse(null))
    const api = await freshClient()

    await api.cancelScan()

    const [, init] = fetchMock.mock.calls[0] ?? []
    expect(new Headers(init?.headers).get('Authorization')).toBe('Bearer kept')
  })

  it('falls back to the stored token when the page URL has an empty token', async () => {
    sessionStorage.setItem('dclean.token', 'kept')
    window.history.replaceState(null, '', '/?token=')
    fetchMock.mockResolvedValue(jsonResponse(null))
    const api = await freshClient()

    await api.cancelScan()

    const [, init] = fetchMock.mock.calls[0] ?? []
    expect(new Headers(init?.headers).get('Authorization')).toBe('Bearer kept')
  })

  it('throws the message of an AppError', async () => {
    fetchMock.mockResolvedValue(jsonResponse({ message: 'not a candidate' }, 400))
    const api = await freshClient()

    await expect(api.clean(['/tmp/x'], 'trash')).rejects.toThrow('not a candidate')
  })

  it('throws a clear error when the answer is not JSON', async () => {
    fetchMock.mockResolvedValue(new Response('<html>', { status: 404, statusText: 'Not Found' }))
    const api = await freshClient()

    await expect(api.getState()).rejects.toThrow('dclean answered 404 Not Found with no JSON')
  })

  it.each([
    [400, 'bad-request'],
    [401, 'session'],
    [403, 'host'],
    [404, 'not-found'],
    [500, 'server'],
  ])('maps the status %i to an ApiError of kind %s', async (status, kind) => {
    fetchMock.mockResolvedValue(jsonResponse({ message: 'refused' }, status))
    const api = await freshClient()

    const error: unknown = await api.getState().catch((caught: unknown) => caught)

    expect(error).toBeInstanceOf(Error)
    expect(error).toMatchObject({
      name: 'ApiError',
      kind,
      status,
      command: 'get_state',
      message: 'refused',
    })
  })

  it('maps a request with no answer to a network ApiError', async () => {
    fetchMock.mockRejectedValue(new TypeError('Failed to fetch'))
    const api = await freshClient()

    await expect(api.listRules()).rejects.toMatchObject({
      kind: 'network',
      status: null,
      command: 'list_rules',
      message: 'dclean did not answer: Failed to fetch',
    })
  })

  it('maps a 5xx page that is not JSON to a network ApiError', async () => {
    fetchMock.mockResolvedValue(new Response('', { status: 502, statusText: 'Bad Gateway' }))
    const api = await freshClient()

    await expect(api.history()).rejects.toMatchObject({
      kind: 'network',
      status: 502,
      message: 'dclean did not answer: the server between answered 502 Bad Gateway',
    })
  })
})

describe('the browser download of the rules', () => {
  afterEach(() => {
    vi.restoreAllMocks()
    vi.unstubAllGlobals()
  })

  it('sends only the ids and clicks a download link', async () => {
    window.history.replaceState(null, '', '/?token=secret')
    const fetchMock = vi.fn<typeof fetch>().mockResolvedValue(jsonResponse('[[rule]]\n'))
    vi.stubGlobal('fetch', fetchMock)
    const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockReturnValue()
    vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:rules')
    vi.spyOn(URL, 'revokeObjectURL').mockReturnValue()
    const api = await freshClient()

    await expect(api.saveRules(['a', 'b'])).resolves.toBe(true)

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe('/api/export_rules')
    expect(init?.body).toBe('{"ids":["a","b"]}')
    expect(click).toHaveBeenCalledOnce()
  })
})

function stubEventSource() {
  vi.stubGlobal(
    'EventSource',
    class {
      addEventListener() {}
      removeEventListener() {}
    },
  )
}

function mockConfig(auto: boolean) {
  vi.doMock('@tauri-apps/api/core', () => ({
    invoke: vi.fn().mockResolvedValue({ dir: '/c', config: { update: { auto } } }),
  }))
}

function mockBundle(path = '/Applications/dclean.app/Contents/Resources') {
  vi.doMock('@tauri-apps/api/path', () => ({ resourceDir: () => Promise.resolve(path) }))
}

describe('whenUpdateReady', () => {
  afterEach(() => {
    vi.doUnmock('@tauri-apps/api/path')
    vi.doUnmock('@tauri-apps/plugin-updater')
    vi.doUnmock('@tauri-apps/api/core')
    vi.unstubAllGlobals()
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__')
  })

  it('under dclean web, takes the version that the server installed, without the updater', async () => {
    const check = vi.fn()
    vi.doMock('@tauri-apps/plugin-updater', () => ({ check }))
    stubEventSource()
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse('9.9.9')))
    vi.resetModules()
    const { whenUpdateReady } = await import('./update.ts')
    const onReady = vi.fn<(update: ReadyUpdate) => void>()

    await whenUpdateReady(onReady)

    expect(onReady).toHaveBeenCalledOnce()
    expect(onReady.mock.calls[0]?.[0]).toMatchObject({ version: '9.9.9' })
    expect(check).not.toHaveBeenCalled()
  })

  it('in the desktop app, offers the update only after its install ends', async () => {
    Reflect.set(window, '__TAURI_INTERNALS__', {})
    const order: string[] = []
    const onReady = vi.fn<(update: ReadyUpdate) => void>(() => {
      order.push('ready')
    })
    const downloadAndInstall = vi.fn(() => {
      order.push('installed')
      return Promise.resolve()
    })
    mockConfig(true)
    mockBundle()
    const close = vi.fn(() => Promise.resolve())
    vi.doMock('@tauri-apps/plugin-updater', () => ({
      check: vi.fn().mockResolvedValue({
        version: '0.2.0',
        downloadAndInstall,
        close,
      }),
    }))
    vi.resetModules()
    const { whenUpdateReady } = await import('./update.ts')

    await whenUpdateReady(onReady)

    expect(order).toEqual(['installed', 'ready'])
    expect(onReady.mock.calls[0]?.[0]).toMatchObject({ version: '0.2.0' })
  })

  it('shares one manual install with startup and keeps the restart available', async () => {
    Reflect.set(window, '__TAURI_INTERNALS__', {})
    mockConfig(true)
    const downloadAndInstall = vi.fn(() => Promise.resolve())
    const check = vi.fn().mockResolvedValue({
      version: '1.0.0',
      downloadAndInstall,
      close: vi.fn(() => Promise.resolve()),
    })
    vi.doMock('@tauri-apps/plugin-updater', () => ({ check }))
    mockBundle()
    vi.resetModules()
    const { installDesktopUpdate, whenUpdateReady } = await import('./update.ts')
    const onReady = vi.fn<(update: ReadyUpdate) => void>()
    await Promise.all([whenUpdateReady(onReady), installDesktopUpdate()])
    expect(await installDesktopUpdate()).toEqual(onReady.mock.calls[0]?.[0])
    expect(check).toHaveBeenCalledOnce()
    expect(downloadAndInstall).toHaveBeenCalledOnce()
  })

  it('explains a translocated bundle before downloading and allows a retry', async () => {
    const downloadAndInstall = vi.fn()
    const close = vi.fn(() => Promise.resolve())
    const check = vi
      .fn()
      .mockResolvedValueOnce({ version: '1.0.0', downloadAndInstall, close })
      .mockResolvedValueOnce(null)
    vi.doMock('@tauri-apps/plugin-updater', () => ({ check }))
    mockBundle('/private/var/folders/a/AppTranslocation/id/d/dclean.app/Contents/Resources')
    vi.resetModules()
    const { installDesktopUpdate } = await import('./update.ts')
    await expect(installDesktopUpdate()).rejects.toThrow('Applications in Finder')
    expect(downloadAndInstall).not.toHaveBeenCalled()
    expect(close).toHaveBeenCalledOnce()
    await expect(installDesktopUpdate()).resolves.toBeNull()
  })

  it('in the desktop app, does not check when [update] auto is off', async () => {
    Reflect.set(window, '__TAURI_INTERNALS__', {})
    const check = vi.fn()
    mockConfig(false)
    check.mockResolvedValue(null)
    vi.doMock('@tauri-apps/plugin-updater', () => ({ check }))
    vi.resetModules()
    const { whenUpdateReady } = await import('./update.ts')

    await whenUpdateReady(vi.fn<(update: ReadyUpdate) => void>())

    expect(check).not.toHaveBeenCalled()
    const { installDesktopUpdate } = await import('./update.ts')
    await expect(installDesktopUpdate()).resolves.toBeNull()
    expect(check).toHaveBeenCalledOnce()
  })
})
