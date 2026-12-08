import type { RuleView } from '@dclean/api'
import { describe, expect, it } from 'vitest'

import { blankDraft, draftFromRule, ruleFromDraft, splitList } from './draft'
import { NO_FILTER, filterRules } from './filters'

function view(patch: Partial<RuleView> = {}): RuleView {
  return {
    id: 'cargo',
    name: 'Rust',
    summary: 'Matches target folders next to Cargo.toml; safe.',
    safety_note: 'The tool creates it again by itself on the next build or install.',
    description: null,
    ecosystem: 'rust',
    safety: 'safe',
    kind: 'project',
    markers: ['Cargo.toml'],
    dirs: ['target'],
    paths: [],
    clean_cmd: 'cargo clean',
    docs_url: null,
    restore: 'cargo build',
    enabled: true,
    min_age_days: 0,
    min_size: 0,
    keep_newest: 0,
    command_only: false,
    origin: 'builtin',
    file: null,
    found_bytes: 0,
    found_count: 0,
    not_evaluated: null,
    ...patch,
  }
}

describe('rule drafts', () => {
  it('splits a list field by line and comma', () => {
    expect(splitList(' a, b\n\n c ,')).toEqual(['a', 'b', 'c'])
  })

  it('keeps only the fields of the kind', () => {
    const draft = { ...blankDraft(), kind: 'cache' as const, markers: 'x', paths: '~/.cache/a' }
    const rule = ruleFromDraft(draft)
    expect(rule.markers).toEqual([])
    expect(rule.paths).toEqual(['~/.cache/a'])
    expect(rule.clean_cmd).toBeNull()
  })

  it('keeps the description of a rule through an edit', () => {
    const rule = view({ description: 'Cargo keeps its build output here.' })
    expect(ruleFromDraft(draftFromRule(rule, 'edit')).description).toBe(
      'Cargo keeps its build output here.',
    )
    expect(ruleFromDraft(draftFromRule(view(), 'edit')).description).toBeNull()
  })

  it('gives a copy a new id and round-trips a rule', () => {
    expect(draftFromRule(view(), 'copy').id).toBe('cargo-copy')
    const rule = ruleFromDraft(draftFromRule(view(), 'edit'))
    expect(rule).toMatchObject({ id: 'cargo', dirs: ['target'], clean_cmd: 'cargo clean' })
  })

  it('keeps keep_newest of a cache rule', () => {
    const versions = view({
      kind: 'cache',
      markers: [],
      dirs: [],
      paths: ['~/.tool/versions/*'],
      keep_newest: 1,
    })
    expect(ruleFromDraft(draftFromRule(versions, 'edit')).keep_newest).toBe(1)
  })
})

describe('filterRules', () => {
  const rules = [
    view(),
    view({ id: 'zig', origin: 'custom', ecosystem: 'zig', enabled: false }),
    view({ id: 'pip', origin: 'proposed', kind: 'cache', safety: 'caution' }),
    view({ id: 'bazel', origin: 'package', ecosystem: 'bazel' }),
    view({ id: 'buck', origin: 'external', ecosystem: 'buck' }),
  ]
  const ids = (filter: Partial<typeof NO_FILTER>) =>
    filterRules(rules, { ...NO_FILTER, ...filter }).map((rule) => rule.id)

  it('filters by origin, ecosystem, safety, state, and kind', () => {
    expect(ids({})).toEqual(['cargo', 'zig', 'pip', 'bazel', 'buck'])
    expect(ids({ origin: 'proposed' })).toEqual(['pip'])
    expect(ids({ origin: 'package' })).toEqual(['bazel'])
    expect(ids({ origin: 'external' })).toEqual(['buck'])
    expect(ids({ ecosystem: 'zig' })).toEqual(['zig'])
    expect(ids({ safety: 'caution' })).toEqual(['pip'])
    expect(ids({ state: 'off' })).toEqual(['zig'])
    expect(ids({ kind: 'cache' })).toEqual(['pip'])
  })
})
