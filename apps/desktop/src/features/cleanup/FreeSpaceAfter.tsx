import type { FreeAfter } from '@dclean/api'

import { volumeLabel } from '@/features/shell/disk-meter'
import { formatBytes } from '@/lib/format'

/**
 * The free space of each volume now and after a permanent delete of the selection, from
 * `measureSelection`. A move to the Trash keeps the bytes on the same disk, so the note says when
 * it frees them.
 */
export function FreeSpaceAfter({ free }: { free: FreeAfter }) {
  if (free.volumes.length === 0 && free.left_out.length === 0) {
    return null
  }
  return (
    <div aria-label="Free space after the selection" className="text-xs text-muted-foreground">
      {free.volumes.map((volume) => (
        <p key={volume.mount} title={volume.mount}>
          <span className="font-medium text-foreground">{volumeLabel(volume.mount)}:</span>{' '}
          <span className="measured">{formatBytes(volume.free_bytes)}</span> free now,{' '}
          <span className="measured text-foreground">{formatBytes(volume.free_after)}</span> after
          Delete permanently
        </p>
      ))}
      {free.volumes.length > 0 && (
        <p>Move to Trash keeps the bytes on the disk: it frees space when the Trash is emptied.</p>
      )}
      {free.left_out.length > 0 && (
        <p>
          <span className="font-medium text-foreground">Left out, volume unknown:</span>{' '}
          {free.left_out.join(', ')}
        </p>
      )}
    </div>
  )
}
