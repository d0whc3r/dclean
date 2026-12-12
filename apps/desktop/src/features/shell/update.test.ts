// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest'

import { offerUpdate, watchUpdateMenu } from './update'

const whenUpdateReady = vi.hoisted(() => vi.fn())
type ToastOptions = { action: { label: string; onClick: () => void } }
const toast = vi.hoisted(() => vi.fn<(text: string, options?: ToastOptions) => void>())
const installDesktopUpdate = vi.hoisted(() => vi.fn())
const onUpdateMenu = vi.hoisted(() => vi.fn<(request: () => void) => Promise<() => void>>())
const isTauri = vi.hoisted(() => vi.fn())
vi.mock('@dclean/api', () => ({ whenUpdateReady, isTauri, installDesktopUpdate, onUpdateMenu }))
vi.mock('sonner', () => ({ toast }))

afterEach(() => {
  vi.resetAllMocks()
})

describe('offerUpdate', () => {
  it('shows nothing until an update is ready', async () => {
    whenUpdateReady.mockImplementation(() => Promise.resolve())
    await offerUpdate()
    expect(toast).not.toHaveBeenCalled()
  })

  it('offers a restart in a toast once the update is ready', async () => {
    const restart = vi.fn(() => Promise.resolve())
    whenUpdateReady.mockImplementation((onReady: (u: unknown) => void) => {
      onReady({ version: '0.2.0', restart })
      return Promise.resolve()
    })
    await offerUpdate()

    expect(toast).toHaveBeenCalledOnce()
    const [text, options] = toast.mock.calls[0] ?? []
    expect(text).toBe('dclean 0.2.0 is ready.')
    expect(options?.action.label).toBe('Restart')
    options?.action.onClick()
    expect(restart).toHaveBeenCalledOnce()
  })

  it('offers the restart again when the restart fails', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {})
    const restart = vi.fn(() => Promise.reject(new Error('a scan is running')))
    whenUpdateReady.mockImplementation((onReady: (u: unknown) => void) => {
      onReady({ version: '0.2.0', restart })
      return Promise.resolve()
    })
    await offerUpdate()
    toast.mock.calls[0]?.[1]?.action.onClick()
    await vi.waitFor(() => {
      expect(toast).toHaveBeenCalledTimes(3)
    })
    expect(toast.mock.calls[2]?.[0]).toBe('dclean 0.2.0 is ready.')
  })

  it('reports the manual check and removes the native menu listener', async () => {
    isTauri.mockReturnValue(true)
    const stop = vi.fn<() => void>()
    onUpdateMenu.mockResolvedValue(stop)
    installDesktopUpdate.mockResolvedValue(null)
    const cleanup = watchUpdateMenu()
    onUpdateMenu.mock.calls[0]?.[0]()
    await vi.waitFor(() => expect(toast.mock.calls.at(-1)?.[0]).toBe('dclean is up to date.'))
    cleanup?.()
    await vi.waitFor(() => expect(stop).toHaveBeenCalledOnce())
  })

  it('shows a desktop failure with the reason', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {})
    isTauri.mockReturnValue(true)
    whenUpdateReady.mockRejectedValue(new Error('read-only copy'))
    await offerUpdate()
    expect(toast).toHaveBeenCalledWith(
      'Cannot update dclean',
      expect.objectContaining({ description: 'read-only copy' }),
    )
  })

  it('only logs a failed web update', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {})
    whenUpdateReady.mockRejectedValue(new Error('offline'))
    await offerUpdate()
    expect(toast).not.toHaveBeenCalled()
    expect(error).toHaveBeenCalledOnce()
  })
})
