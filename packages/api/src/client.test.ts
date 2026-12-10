// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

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

describe('checkUpdate', () => {
  afterEach(() => {
    vi.doUnmock('@tauri-apps/plugin-updater')
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__')
  })

  it('finds no update under dclean web, without a call to the updater', async () => {
    const check = vi.fn()
    vi.doMock('@tauri-apps/plugin-updater', () => ({ check }))
    vi.resetModules()
    const { checkUpdate } = await import('./update.ts')

    await expect(checkUpdate()).resolves.toBeNull()
    expect(check).not.toHaveBeenCalled()
  })

  it('returns the version of the update in the desktop app', async () => {
    Reflect.set(window, '__TAURI_INTERNALS__', {})
    vi.doMock('@tauri-apps/plugin-updater', () => ({
      check: vi.fn().mockResolvedValue({ version: '0.2.0', downloadAndInstall: vi.fn() }),
    }))
    vi.resetModules()
    const { checkUpdate } = await import('./update.ts')

    await expect(checkUpdate()).resolves.toMatchObject({ version: '0.2.0' })
  })
})
