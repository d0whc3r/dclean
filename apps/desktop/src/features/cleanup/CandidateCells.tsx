import type { Candidate } from '@dclean/api'

import { ecoColor } from '@/lib/ecosystems'
import { formatBytes } from '@/lib/format'

/** Why a row is a candidate: the marker next to it, or a tool cache. */
export function Proof({ marker }: { marker: string | null }) {
  return (
    <span className="block text-xs text-muted-foreground">
      {marker === null ? (
        'tool cache'
      ) : (
        <>
          next to <span className="measured text-foreground/80">{marker}</span>
        </>
      )}
    </span>
  )
}

/** The size of a candidate, with a bar against the largest one. */
export function CandidateSize({ candidate, largest }: { candidate: Candidate; largest: number }) {
  return (
    <span className="grid justify-items-end gap-1">
      <span className="measured">{formatBytes(candidate.size)}</span>
      <span className="h-1 w-[72px] overflow-hidden rounded-sm bg-border">
        <span
          className="block h-full rounded-r-sm"
          style={{
            width: `${Math.max(2, (candidate.size / largest) * 100)}%`,
            background: ecoColor(candidate.ecosystem),
          }}
        />
      </span>
    </span>
  )
}
