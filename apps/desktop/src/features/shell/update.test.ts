// @vitest-environment happy-dom
import type { ReadyUpdate, UpdateProgress } from '@dclean/api'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { offerUpdate, watchUpdateMenu } from './update'

const whenUpdateReady = vi.hoisted(() => vi.fn())
type ToastOptions = {
  id?: string
  duration?: number
  description?: string
  action?: { label: string; onClick: () => void }
}
const toast = vi.hoisted(() => ({
  loading: vi.fn<(text: string, options?: ToastOptions) => void>(),
  info: vi.fn<(text: string, options?: ToastOptions) => void>(),
  success: vi.fn<(text: string, options?: ToastOptions) => void>(),
  error: vi.fn<(text: string, options?: ToastOptions) => void>(),
}))
const installDesktopUpdate = vi.hoisted(() => vi.fn())
const onUpdateMenu = vi.hoisted(() => vi.fn<(request: () => void) => Promise<() => void>>())
const isTauri = vi.hoisted(() => vi.fn())
const getState = vi.hoisted(() => vi.fn())
vi.mock('@dclean/api', () => ({
  api: { getState },
  whenUpdateReady,
  isTauri,
  installDesktopUpdate,
  onUpdateMenu,
}))
vi.mock('sonner', () => ({ toast }))

afterEach(() => {
  vi.resetAllMocks()
})

describe('offerUpdate', () => {
  it('shows nothing until an update is downloading or ready', async () => {
    whenUpdateReady.mockImplementation(
      (_onReady: (u: ReadyUpdate) => void, onProgress?: (p: UpdateProgress) => void) => {
        onProgress?.({ phase: 'checking' })
        return Promise.resolve()
      },
    )
    await offerUpdate()
    expect(toast.loading).not.toHaveBeenCalled()
    expect(toast.success).not.toHaveBeenCalled()
  })

  it('shows download and install progress then offers a restart once the update is ready', async () => {
    const restart = vi.fn(() => Promise.resolve())
    whenUpdateReady.mockImplementation(
      (onReady: (u: ReadyUpdate) => void, onProgress?: (p: UpdateProgress) => void) => {
        onProgress?.({
          phase: 'downloading',
          version: '0.7.0',
          downloaded: 512 * 1024,
          total: 1024 * 1024,
        })
        onProgress?.({ phase: 'installing', version: '0.7.0' })
        onReady({ version: '0.7.0', restart })
        return Promise.resolve()
      },
    )
    await offerUpdate()

    expect(toast.loading).toHaveBeenCalledWith(
      'Downloading dclean 0.7.0… 50%',
      expect.objectContaining({ description: '512.0 KiB of 1.0 MiB' }),
    )
    expect(toast.loading).toHaveBeenCalledWith(
      'Installing dclean 0.7.0…',
      expect.objectContaining({ id: 'desktop-update' }),
    )
    expect(toast.success).toHaveBeenCalledOnce()
    const [text, options] = toast.success.mock.calls[0] ?? []
    expect(text).toBe('dclean 0.7.0 is ready.')
    expect(options?.action?.label).toBe('Restart')
    options?.action?.onClick()
    expect(restart).toHaveBeenCalledOnce()
  })

  it('offers the restart again when the restart fails', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {})
    const restart = vi.fn(() => Promise.reject(new Error('a scan is running')))
    whenUpdateReady.mockImplementation((onReady: (u: ReadyUpdate) => void) => {
      onReady({ version: '0.7.0', restart })
      return Promise.resolve()
    })
    await offerUpdate()
    toast.success.mock.calls[0]?.[1]?.action?.onClick()
    await vi.waitFor(() => {
      expect(toast.error).toHaveBeenCalledWith('Cannot restart now. The log has the reason.')
      expect(toast.success).toHaveBeenCalledTimes(2)
    })
    expect(toast.success.mock.calls[1]?.[0]).toBe('dclean 0.7.0 is ready.')
  })

  it('shows a desktop failure with the reason', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {})
    isTauri.mockReturnValue(true)
    whenUpdateReady.mockRejectedValue(new Error('read-only copy'))
    await offerUpdate()
    expect(toast.error).toHaveBeenCalledWith(
      'Cannot update dclean',
      expect.objectContaining({ description: 'read-only copy' }),
    )
  })

  it('only logs a failed web update', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {})
    whenUpdateReady.mockRejectedValue(new Error('offline'))
    await offerUpdate()
    expect(toast.error).not.toHaveBeenCalled()
    expect(error).toHaveBeenCalledOnce()
  })
})

describe('watchUpdateMenu', () => {
  it('reports up-to-date with the current version on manual check and removes the menu listener', async () => {
    isTauri.mockReturnValue(true)
    const stop = vi.fn<() => void>()
    onUpdateMenu.mockResolvedValue(stop)
    getState.mockResolvedValue({ version: '0.6.1' })
    installDesktopUpdate.mockResolvedValue(null)
    const cleanup = watchUpdateMenu()
    onUpdateMenu.mock.calls[0]?.[0]()
    await vi.waitFor(() =>
      expect(toast.info).toHaveBeenCalledWith(
        'dclean is up to date.',
        expect.objectContaining({
          id: 'desktop-update',
          description: 'You are running the latest version (v0.6.1).',
        }),
      ),
    )
    expect(toast.loading).toHaveBeenCalledWith(
      'Checking for updates…',
      expect.objectContaining({ id: 'desktop-update' }),
    )
    cleanup?.()
    await vi.waitFor(() => expect(stop).toHaveBeenCalledOnce())
  })

  it('reports download progress and ready state on manual check when an update exists', async () => {
    isTauri.mockReturnValue(true)
    onUpdateMenu.mockResolvedValue(vi.fn<() => void>())
    const restart = vi.fn(() => Promise.resolve())
    installDesktopUpdate.mockImplementation((onProgress?: (p: UpdateProgress) => void) => {
      onProgress?.({ phase: 'downloading', version: '0.7.0', downloaded: 2048, total: null })
      onProgress?.({ phase: 'installing', version: '0.7.0' })
      return Promise.resolve({ version: '0.7.0', restart })
    })
    watchUpdateMenu()
    onUpdateMenu.mock.calls[0]?.[0]()
    await vi.waitFor(() =>
      expect(toast.success).toHaveBeenCalledWith(
        'dclean 0.7.0 is ready.',
        expect.objectContaining({ id: 'desktop-update' }),
      ),
    )
    expect(toast.loading).toHaveBeenCalledWith(
      'Downloading dclean 0.7.0…',
      expect.objectContaining({ description: '2.0 KiB' }),
    )
  })
})
