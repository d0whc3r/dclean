import type { SizeNote } from '@dclean/api'

/** One sentence per note: why a size can differ from what a cleanup frees. */
export const SIZE_NOTE_TEXT: Record<SizeNote, string> = {
  hard_links: 'Some files have hard links outside, so their blocks stay after the cleanup.',
  sparse: 'Some files are sparse: their logical size is above their disk usage.',
  compressed: 'The filesystem compresses some files: their logical size is above their disk usage.',
  clones:
    'The filesystem can share blocks between files (clones, reflinks), so a cleanup can free less.',
  unreadable: 'Some entries could not be read, so their bytes are not counted.',
  snapshots:
    'Local snapshots keep the blocks of deleted files until they expire, so free space can grow later.',
  cloud_only: 'Some files are in the cloud only, so they take no local space.',
}

/** The notes that make the reclaimable bytes an estimate, as `SizeNote::is_estimate` in Rust. */
export function estimateNotes(notes: readonly SizeNote[]): SizeNote[] {
  return notes.filter((note) => note === 'clones' || note === 'unreadable' || note === 'snapshots')
}
