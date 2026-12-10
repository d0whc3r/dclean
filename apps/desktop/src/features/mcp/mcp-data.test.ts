import type { McpCall } from '@dclean/api'
import { describe, expect, it } from 'vitest'

import { callResult } from './mcp-data'

const CALL: McpCall = {
  id: 1,
  at: '2026-12-07T10:00:00Z',
  tool: 'trash',
  args: '',
  ok: false,
  error: null,
  trashed_bytes: 0,
}

describe('callResult', () => {
  it('says why a call failed, also when the call has no error text', () => {
    expect(callResult({ ...CALL, error: 'moving to the Trash is off' })).toBe(
      'Failed: moving to the Trash is off',
    )
    expect(callResult(CALL)).toBe('Failed: no message')
    expect(callResult({ ...CALL, ok: true })).toBe('Succeeded')
  })
})
