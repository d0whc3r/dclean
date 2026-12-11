// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest'

import { offerUpdate } from './update'

const whenUpdateReady = vi.hoisted(() => vi.fn())
type ToastOptions = { action: { label: string; onClick: () => void } }
const toast = vi.hoisted(() => vi.fn<(text: string, options?: ToastOptions) => void>())
vi.mock('@dclean/api', () => ({ whenUpdateReady }))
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

  it('only logs a failed update', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {})
    whenUpdateReady.mockRejectedValue(new Error('offline'))
    await offerUpdate()
    expect(toast).not.toHaveBeenCalled()
    expect(error).toHaveBeenCalledOnce()
  })
})
