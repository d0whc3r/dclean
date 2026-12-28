import type { Exclusion } from '@dclean/api'
import { useState } from 'react'

import { ViewHead } from '@/components/ViewHead'
import { SectionPending } from '@/features/shell/NoScan'
import { useKeepKey } from '@/lib/scan-events'

import { ConfirmChange } from './ConfirmChange'
import { ExclusionFilters } from './ExclusionFilters'
import { ExclusionForm } from './ExclusionForm'
import {
  type Change,
  filterEntries,
  type KindFilter,
  type StateFilter,
  useEditExclusion,
  useExclusions,
} from './exclusions'
import { ExclusionTable } from './ExclusionTable'

const EMPTY: Exclusion = { path: '', kind: 'protect' }

/** The protected and ignored paths, with add, edit, remove, and swap. */
export function Protected() {
  const read = useExclusions()
  const list = read.data
  const keepKey = useKeepKey(read)
  const [query, setQuery] = useState('')
  const [kind, setKind] = useState<KindFilter>('all')
  const [state, setState] = useState<StateFilter>('all')
  const [draft, setDraft] = useState<Exclusion>(EMPTY)
  const [editing, setEditing] = useState<Exclusion | null>(null)
  const [pending, setPending] = useState<Change | null>(null)
  const save = useEditExclusion(list?.epoch ?? 0, () => {
    setDraft(EMPTY)
    setEditing(null)
  })

  if (list === undefined) {
    return <SectionPending label="Reading the protected paths" />
  }
  const shown = filterEntries(list.entries, query, kind, state)
  const protectedCount = list.entries.filter((entry) => entry.kind === 'protect').length
  const ask = (change: Change) => {
    save.reset()
    setPending(change)
  }

  return (
    <section aria-labelledby="protected-h" className="grid content-start gap-4">
      <ViewHead id="protected-h" title="Protected paths">
        {protectedCount} protected and {list.entries.length - protectedCount} ignored. dclean never
        proposes them. A protected path covers the folder and everything in it; an ignored path
        covers that one folder.
      </ViewHead>
      <ExclusionForm
        draft={draft}
        editing={editing}
        busy={save.isPending}
        onDraft={setDraft}
        onSubmit={() => ask({ from: editing, to: { path: draft.path.trim(), kind: draft.kind } })}
        onCancel={() => {
          setEditing(null)
          setDraft(EMPTY)
        }}
      />
      {save.error !== null && (
        <p role="alert" className="text-sm text-destructive">
          Nothing changed: {save.error.message}
        </p>
      )}
      <ExclusionFilters
        query={query}
        kind={kind}
        state={state}
        shown={shown.length}
        onQuery={setQuery}
        onKind={setKind}
        onState={setState}
      />
      <ExclusionTable
        entries={shown}
        saved={list.entries}
        keepKey={keepKey === null ? null : JSON.stringify([keepKey, query, kind, state])}
        busy={save.isPending}
        onEdit={(entry) => {
          setEditing({ path: entry.path, kind: entry.kind })
          setDraft({ path: entry.path, kind: entry.kind })
        }}
        onChange={ask}
      />
      {pending !== null && (
        <ConfirmChange
          change={pending}
          onClose={() => setPending(null)}
          onConfirm={() => {
            save.mutate(pending)
            setPending(null)
          }}
        />
      )}
    </section>
  )
}
