// @vitest-environment happy-dom
import type { ScanProgress as Progress } from '@dclean/api'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { ScanProgress } from './ScanProgress'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const PROGRESS: Progress = {
  phase: 'tree',
  elapsed_ms: 4200,
  entries_per_sec: 1500,
  entries: 6300,
  bytes: 3 * 1024 ** 3,
  current: '/home/u/code/web',
  unreadable: 4,
  candidates: 0,
  cleanable_bytes: 0,
  done: 0,
  total: 0,
}

function render(progress: Progress | null, onStop = vi.fn<() => void>()) {
  const host = document.createElement('div')
  document.body.append(host)
  act(() => {
    createRoot(host).render(<ScanProgress progress={progress} stopping={false} onStop={onStop} />)
  })
  return document.body.textContent ?? ''
}

afterEach(() => {
  document.body.innerHTML = ''
})

describe('ScanProgress', () => {
  it('shows the phase, the counts, the speed, the elapsed time, and the current folder', () => {
    const text = render(PROGRESS)
    expect(text).toContain('Reading the tree')
    expect(text).toContain('6,300 entries, 3.0 GiB, 1,500 entries/s, 4.2 s, 4 unreadable')
    expect(text).toContain('/home/u/code/web')
  })

  it('names each later phase', () => {
    expect(render({ ...PROGRESS, phase: 'matching' })).toContain('Matching the rules')
    expect(render({ ...PROGRESS, phase: 'measuring' })).toContain('Measuring the candidates')
    expect(render({ ...PROGRESS, phase: 'caches' })).toContain('Reading the global caches')
  })

  it('shows zeros before the first progress event, and Stop calls back', () => {
    const onStop = vi.fn<() => void>()
    const text = render(null, onStop)
    expect(text).toContain('Reading the tree: 0 entries, 0 B, 0 entries/s, 0.0 s, 0 unreadable')
    act(() => document.querySelector('button')?.click())
    expect(onStop).toHaveBeenCalledOnce()
  })
})
