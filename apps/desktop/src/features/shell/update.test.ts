// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest'

import { offerUpdate } from './update'

const checkUpdate = vi.hoisted(() => vi.fn())
type ToastOptions = { action: { onClick: () => void } }
const toast = vi.hoisted(() => vi.fn<(text: string, options?: ToastOptions) => void>())
vi.mock('@dclean/api', () => ({ checkUpdate }))
vi.mock('sonner', () => ({ toast }))

afterEach(() => {
  vi.resetAllMocks()
})

describe('offerUpdate', () => {
  it('shows nothing when there is no update', async () => {
    checkUpdate.mockResolvedValue(null)
    await offerUpdate()
    expect(toast).not.toHaveBeenCalled()
  })

  it('offers the update in a toast whose action installs it', async () => {
    const install = vi.fn(() => Promise.resolve())
    checkUpdate.mockResolvedValue({ version: '0.2.0', install })
    await offerUpdate()

    expect(toast).toHaveBeenCalledOnce()
    const [text, options] = toast.mock.calls[0] ?? []
    expect(text).toBe('dclean 0.2.0 is available.')
    options?.action.onClick()
    expect(install).toHaveBeenCalledOnce()
  })

  it('only logs a failed check', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {})
    checkUpdate.mockRejectedValue(new Error('offline'))
    await offerUpdate()
    expect(toast).not.toHaveBeenCalled()
    expect(error).toHaveBeenCalledOnce()
  })
})
