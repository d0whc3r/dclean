import type { Exclusion } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Input } from '@dclean/ui/components/input'
import { Segmented } from '@dclean/ui/patterns/segmented'

/** The form that adds a path, or edits the entry `editing`. */
export function ExclusionForm({
  draft,
  editing,
  busy,
  onDraft,
  onSubmit,
  onCancel,
}: {
  draft: Exclusion
  editing: Exclusion | null
  busy: boolean
  onDraft: (draft: Exclusion) => void
  onSubmit: () => void
  onCancel: () => void
}) {
  const empty = draft.path.trim() === ''
  const unchanged =
    editing !== null && draft.path.trim() === editing.path && draft.kind === editing.kind
  let why: string | undefined
  if (empty) {
    why = 'Type a path first'
  } else if (unchanged) {
    why = 'Change the path or the kind first'
  }
  return (
    <form
      aria-label={editing === null ? 'Add a path' : `Edit ${editing.path}`}
      className="flex flex-wrap items-center gap-2"
      onSubmit={(event) => {
        event.preventDefault()
        onSubmit()
      }}
    >
      <Input
        aria-label="Path"
        placeholder="/path/to/folder or ~/folder"
        className="w-96 measured max-md:w-full"
        value={draft.path}
        onChange={(event) => onDraft({ ...draft, path: event.target.value })}
      />
      <Segmented
        label="Kind"
        value={draft.kind}
        options={[
          { value: 'protect', label: 'Protect' },
          { value: 'ignore', label: 'Ignore' },
        ]}
        onValueChange={(kind) => onDraft({ ...draft, kind })}
      />
      <Button type="submit" size="sm" disabled={why !== undefined || busy} title={why}>
        {editing === null ? 'Add' : 'Save edit'}
      </Button>
      {editing !== null && (
        <Button type="button" variant="ghost" size="sm" onClick={onCancel}>
          Cancel edit
        </Button>
      )}
    </form>
  )
}
