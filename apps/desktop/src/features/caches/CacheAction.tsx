import type { Candidate } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { ListX, SquareTerminal, Trash2 } from 'lucide-react'
import { useState } from 'react'

import { usePathJob } from '@/lib/job-queries'

import type { CacheActions } from './cache-columns'
import { CacheMenu } from './CacheMenu'
import { engineOf } from './engine'
import { RemoveItemDialog } from './RemoveItemDialog'

/**
 * The actions of a cache row: Run for its official clean command, else Trash for a folder that
 * dclean may clean, else "Remove one…" when the rule lists its items, and a menu of basic
 * actions. It waits while a job of the cache runs.
 */
export function CacheAction({
  cache,
  onTrash,
  onRun,
  onExplore,
  ...props
}: { cache: Candidate } & CacheActions) {
  const { active } = usePathJob(cache.path)
  const [removing, setRemoving] = useState(false)
  const busy = props.busy || active
  // A report-only match is never cleaned, and a container engine is no folder.
  const trash = cache.clean_cmd == null && !cache.report_only && engineOf(cache) === null
  const removable = cache.items.length > 0
  const main = cache.clean_cmd != null || trash
  return (
    <span className="flex items-center gap-1">
      {cache.clean_cmd != null && (
        <Button
          variant="outline"
          size="sm"
          disabled={busy}
          aria-label={`Run ${cache.clean_cmd}`}
          onClick={() => onRun(cache.path)}
        >
          <SquareTerminal aria-hidden="true" />
          Run
        </Button>
      )}
      {trash && (
        <Button
          variant="outline"
          size="sm"
          disabled={busy}
          aria-label={`Move ${cache.path} to the Trash`}
          onClick={() => onTrash(cache.path)}
        >
          <Trash2 aria-hidden="true" />
          Trash
        </Button>
      )}
      {removable && !main && (
        <Button variant="outline" size="sm" disabled={busy} onClick={() => setRemoving(true)}>
          <ListX aria-hidden="true" />
          Remove one…
        </Button>
      )}
      <CacheMenu
        cache={cache}
        onExplore={onExplore}
        onRemoveOne={main && removable ? () => setRemoving(true) : null}
      />
      {removable && (
        <RemoveItemDialog cache={cache} open={removing} onClose={() => setRemoving(false)} />
      )}
    </span>
  )
}
