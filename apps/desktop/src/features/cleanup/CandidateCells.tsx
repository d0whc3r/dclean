import type { Candidate } from '@dclean/api'
import type { Safety } from '@dclean/ui/patterns/safety'

import { ecoColor, SAFETY_COLOR } from '@/lib/ecosystems'
import { formatBytes, formatCount, splitPath } from '@/lib/format'

const SAFETY_LABEL: Record<Safety, string> = {
  safe: 'Safe',
  caution: 'Caution',
  dangerous: 'Dangerous',
}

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
            width: `${Math.max(2, (candidate.size / Math.max(1, largest)) * 100)}%`,
            background: ecoColor(candidate.ecosystem),
          }}
        />
      </span>
    </span>
  )
}

/**
 * Renders `path` with the shared `prefix` dimmed so the project and artifact folder stand out.
 */
export function DimmedPath({ path, prefix }: { path: string; prefix: string }) {
  const { dir, name } = splitPath(path)
  const hasPrefix = prefix.length > 0 && dir.startsWith(prefix)
  const restDir = hasPrefix ? dir.slice(prefix.length) : dir
  return (
    <span className="font-mono text-[0.9em] wrap-anywhere">
      {hasPrefix && <span className="text-muted-foreground/60">{prefix}</span>}
      <span className="text-foreground/80">{restDir}</span>
      <b className="font-medium text-foreground">{name}</b>
    </span>
  )
}

/** Relative stale-age pill when a candidate's project has been unchanged for 30+ days. */
export function AgeBadge({ days }: { days: number | null }) {
  if (days === null || days <= 0) {
    return null
  }
  return (
    <span className="inline-flex items-center rounded bg-muted px-1.5 py-0.5 text-[11px] font-medium text-muted-foreground">
      {days}d stale
    </span>
  )
}

/** Compact safety breakdown (e.g. "3 Safe · 1 Caution") for group headers and selection warnings. */
export function SafetySummary({ counts }: { counts: Record<Safety, number> }) {
  const parts = (['safe', 'caution', 'dangerous'] as const).filter((level) => counts[level] > 0)
  if (parts.length === 0) {
    return null
  }
  return (
    <span className="inline-flex flex-wrap items-center gap-1.5 text-xs">
      {parts.map((level, index) => (
        <span key={level} className="inline-flex items-center gap-1">
          {index > 0 && (
            <span aria-hidden="true" className="text-muted-foreground/60">
              ·
            </span>
          )}
          <span
            aria-hidden="true"
            className="inline-block size-1.5 rounded-full"
            style={{ background: SAFETY_COLOR[level] }}
          />
          <span className="measured text-muted-foreground">
            {formatCount(counts[level])} {SAFETY_LABEL[level]}
          </span>
        </span>
      ))}
    </span>
  )
}
