import { describe, expect, it } from 'vitest'

import { EMPTY_FORM, fillDays, peakDay, toFilter } from './filters'

describe('toFilter', () => {
  it('sends null for every empty field', () => {
    expect(toFilter(EMPTY_FORM)).toEqual({
      since: null,
      until: null,
      method: null,
      ecosystem: null,
      rule_id: null,
      ok: null,
      project: null,
    })
  })

  it('maps the days to UTC seconds and counts the last day in full', () => {
    const filter = toFilter({ ...EMPTY_FORM, from: '2026-12-01', to: '2026-12-01' })

    expect(filter.since).toBe(Date.UTC(2026, 11, 1) / 1000)
    expect(filter.until).toBe(Date.UTC(2026, 11, 2) / 1000)
  })

  it('maps the result, the method, the rule, and a trimmed project', () => {
    const filter = toFilter({
      ...EMPTY_FORM,
      method: 'trash',
      ruleId: 'node',
      ecosystem: 'js',
      result: 'failed',
      project: '  /src/app ',
    })

    expect(filter).toMatchObject({
      method: 'trash',
      rule_id: 'node',
      ecosystem: 'js',
      ok: false,
      project: '/src/app',
    })
    expect(toFilter({ ...EMPTY_FORM, result: 'ok' }).ok).toBe(true)
  })

  it('ignores an invalid day', () => {
    expect(toFilter({ ...EMPTY_FORM, from: 'not a day' }).since).toBeNull()
  })
})

describe('fillDays', () => {
  it('adds the missing days with zero bytes', () => {
    const days = fillDays([
      { day: '2026-11-30', freed_bytes: 5, trashed_bytes: 0, cleanups: 1, failures: 0 },
      { day: '2026-12-02', freed_bytes: 7, trashed_bytes: 0, cleanups: 2, failures: 0 },
    ])

    expect(days.map((d) => [d.day, d.freed_bytes])).toEqual([
      ['2026-11-30', 5],
      ['2026-12-01', 0],
      ['2026-12-02', 7],
    ])
  })

  it('returns nothing for no days', () => {
    expect(fillDays([])).toEqual([])
  })
})

describe('peakDay', () => {
  it('picks the day with the most bytes', () => {
    expect(
      peakDay([
        { day: 'a', freed_bytes: 1, trashed_bytes: 0, cleanups: 1, failures: 0 },
        { day: 'b', freed_bytes: 9, trashed_bytes: 0, cleanups: 1, failures: 0 },
      ])?.day,
    ).toBe('b')
    expect(peakDay([])).toBeUndefined()
  })
})
