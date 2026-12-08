import type { DuplicateGroup, Duplicates } from '@dclean/api'

/** The paths of the group members that the user picked to move to the Trash. */
export type Selection = ReadonlySet<string>

/** Nothing is selected until the user picks a copy. */
export function defaultSelection(): Selection {
  return new Set()
}

/** Only a member of a group can be selected; a path of a hard link set never. */
export function canSelect(found: Duplicates, path: string): boolean {
  return found.groups.some((group) => group.files.some((file) => file.path === path))
}

export function toggle(selection: Selection, path: string): Selection {
  const next = new Set(selection)
  if (!next.delete(path)) {
    next.add(path)
  }
  return next
}

/** True when the selection would move every copy of `group`. */
export function keepsNoCopy(group: DuplicateGroup, selection: Selection): boolean {
  return group.files.every((file) => selection.has(file.path))
}

/** Move to Trash needs a selected member, and keeps at least one copy of each group. */
export function canRemove(found: Duplicates, selection: Selection): boolean {
  return (
    found.groups.some((group) => group.files.some((file) => selection.has(file.path))) &&
    !found.groups.some((group) => keepsNoCopy(group, selection))
  )
}

/** The bytes of the selected members. */
export function selectedBytes(found: Duplicates, selection: Selection): number {
  return found.groups.reduce(
    (sum, group) => sum + group.len * group.files.filter((file) => selection.has(file.path)).length,
    0,
  )
}
