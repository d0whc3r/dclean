import { describe, expect, it } from 'vitest'

import { dayBars, shortDay } from './chart-data'

describe('dayBars', () => {
  const days = [
    {
      day: '2026-12-01',
      freed_bytes: 300,
      trashed_bytes: 100,
      command_bytes: 0,
      cleanups: 2,
      failures: 0,
    },
    {
      day: '2026-12-03',
      freed_bytes: 50,
      trashed_bytes: 50,
      command_bytes: 0,
      cleanups: 1,
      failures: 4,
    },
  ]

  it('splits the Trash from the permanent bytes and fills the missing day', () => {
    const bars = dayBars(days, false)

    expect(bars.map((b) => [b.day, b.permanent_bytes, b.trashed_bytes])).toEqual([
      ['2026-12-01', 200, 100],
      ['2026-12-02', 0, 0],
      ['2026-12-03', 0, 50],
    ])
  })

  it('adds up every field for the running totals', () => {
    const last = dayBars(days, true).at(-1)

    expect(last).toEqual({
      day: '2026-12-03',
      freed_bytes: 350,
      trashed_bytes: 150,
      command_bytes: 0,
      deleted_bytes: 200,
      permanent_bytes: 200,
      cleanups: 3,
      failures: 4,
    })
  })
})

describe('shortDay', () => {
  it('names the month and the day in UTC', () => {
    expect(shortDay('2026-12-07')).toBe('Dec 7')
  })
})
