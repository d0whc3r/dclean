import { Checkbox } from '@dclean/ui/components/checkbox'
import { Input } from '@dclean/ui/components/input'
import { Label } from '@dclean/ui/components/label'
import { Segmented } from '@dclean/ui/patterns/segmented'
import { useId } from 'react'

import type { Draft } from './draft'
import { SafetySelect } from './SafetySelect'

const KINDS = [
  { value: 'project', label: 'Project artifact' },
  { value: 'cache', label: 'Tool cache' },
] as const

const MIB = 1024 ** 2

const TEXTAREA =
  'min-h-16 w-full rounded-lg border border-input bg-transparent px-2.5 py-1.5 font-mono text-sm outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 dark:bg-input/30'

type Set = (patch: Partial<Draft>) => void

/** One labelled field of the rule editor. */
function Field({
  label,
  hint,
  children,
}: {
  label: string
  hint?: string
  children: (id: string) => React.ReactNode
}) {
  const id = useId()
  return (
    <div className="grid content-start gap-1.5">
      <Label htmlFor={id}>{label}</Label>
      {children(id)}
      {hint !== undefined && <p className="m-0 text-xs text-muted-foreground">{hint}</p>}
    </div>
  )
}

function ListField({
  label,
  hint,
  value,
  onChange,
}: {
  label: string
  hint: string
  value: string
  onChange: (value: string) => void
}) {
  return (
    <Field label={label} hint={hint}>
      {(id) => (
        <textarea
          id={id}
          className={TEXTAREA}
          value={value}
          onChange={(event) => onChange(event.target.value)}
        />
      )}
    </Field>
  )
}

/** Where a rule matches: the markers and dirs of a project rule, or the paths of a cache rule. */
function MatchFields({ draft, set }: { draft: Draft; set: Set }) {
  if (draft.kind === 'cache') {
    return (
      <ListField
        label="Cache paths"
        hint="One per line, absolute or in ~/, for example ~/.cache/zig."
        value={draft.paths}
        onChange={(paths) => set({ paths })}
      />
    )
  }
  return (
    <div className="grid grid-cols-2 gap-3 max-sm:grid-cols-1">
      <ListField
        label="Marker files"
        hint="One per line, for example build.zig. *.ext matches a suffix."
        value={draft.markers}
        onChange={(markers) => set({ markers })}
      />
      <ListField
        label="Artifact folders"
        hint="One per line, next to a marker, for example zig-out."
        value={draft.dirs}
        onChange={(dirs) => set({ dirs })}
      />
    </div>
  )
}

type TextKey = 'id' | 'name' | 'ecosystem' | 'clean_cmd' | 'restore'

function TextInput({
  id,
  field,
  draft,
  set,
  locked,
}: {
  id: string
  field: TextKey
  draft: Draft
  set: Set
  locked: boolean
}) {
  return (
    <Input
      id={id}
      value={draft[field]}
      disabled={locked}
      onChange={(event) => set({ [field]: event.target.value })}
    />
  )
}

/** The fields of the rule editor. `idLocked` keeps the id of a rule that is edited. */
export function RuleFields({
  draft,
  set,
  idLocked,
}: {
  draft: Draft
  set: Set
  idLocked: boolean
}) {
  return (
    <div className="grid gap-3">
      <Segmented
        label="Rule kind"
        value={draft.kind}
        options={KINDS}
        onValueChange={(kind) => set({ kind })}
      />
      <div className="grid grid-cols-2 gap-3 max-sm:grid-cols-1">
        <Field
          label="Id"
          hint="Lowercase letters, digits, and dashes. A built-in id makes an override."
        >
          {(id) => <TextInput id={id} field="id" draft={draft} set={set} locked={idLocked} />}
        </Field>
        <Field label="Name">
          {(id) => <TextInput id={id} field="name" draft={draft} set={set} locked={false} />}
        </Field>
        <Field label="Ecosystem" hint="For example rust, js, or zig.">
          {(id) => <TextInput id={id} field="ecosystem" draft={draft} set={set} locked={false} />}
        </Field>
        <Field label="Safety">
          {(id) => (
            <SafetySelect id={id} value={draft.safety} onChange={(safety) => set({ safety })} />
          )}
        </Field>
      </div>
      <MatchFields draft={draft} set={set} />
      <div className="grid grid-cols-2 gap-3 max-sm:grid-cols-1">
        <Field label="Clean command" hint="Optional, for example zig build --clean.">
          {(id) => <TextInput id={id} field="clean_cmd" draft={draft} set={set} locked={false} />}
        </Field>
        <Field label="How it comes back" hint="Shown before a cleanup.">
          {(id) => <TextInput id={id} field="restore" draft={draft} set={set} locked={false} />}
        </Field>
        <Field label="Minimum age in days" hint="0 keeps every folder.">
          {(id) => (
            <Input
              id={id}
              type="number"
              min={0}
              value={draft.min_age_days}
              onChange={(event) =>
                set({ min_age_days: Math.max(0, event.target.valueAsNumber || 0) })
              }
            />
          )}
        </Field>
        <Field label="Minimum size in MiB" hint="0 keeps every folder.">
          {(id) => (
            <Input
              id={id}
              type="number"
              min={0}
              value={draft.min_size / MIB}
              onChange={(event) =>
                set({ min_size: Math.max(0, Math.round((event.target.valueAsNumber || 0) * MIB)) })
              }
            />
          )}
        </Field>
      </div>
      <Label className="font-normal">
        <Checkbox
          // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
          checked={draft.command_only}
          onCheckedChange={(command_only) => set({ command_only })}
        />
        Clean only with the clean command, never by path
      </Label>
    </div>
  )
}
