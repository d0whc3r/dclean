import { Button } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { TriangleAlert } from 'lucide-react'

import { StateBlock } from '@/components/data'
import { useStartScan } from '@/lib/scan-actions'

/** A banner when the last scan stopped with an error. The results so far stay below it. */
export function ScanError({ message, root }: { message: string; root: string }) {
  const start = useStartScan()
  return (
    <Card role="alert" className="flex flex-wrap items-center gap-3 p-4">
      <TriangleAlert aria-hidden="true" className="size-5 text-destructive" />
      <p className="min-w-0 flex-1">
        <span className="font-medium">The scan stopped.</span>{' '}
        <span className="text-muted-foreground">{message}</span>
      </p>
      <Button variant="outline" disabled={start.isPending} onClick={() => start.mutate(root)}>
        Scan again
      </Button>
    </Card>
  )
}

/** The list when it shows no rows: none found, or the filters hide them all. */
export function Empty({ filtered, onClear }: { filtered: boolean; onClear: () => void }) {
  if (!filtered) {
    return (
      <StateBlock>
        <h2 className="text-lg">Nothing to clean</h2>
        <p className="text-muted-foreground">
          The last scan found no build artifacts in this folder.
        </p>
      </StateBlock>
    )
  }
  return (
    <StateBlock>
      <h2 className="text-lg">Nothing matches these filters</h2>
      <p className="text-muted-foreground">
        The safety, ecosystem, or size filters hide every item.
      </p>
      <Button variant="outline" onClick={onClear}>
        Clear filters
      </Button>
    </StateBlock>
  )
}

export function NoCurrent() {
  return (
    <Card role="region" aria-label="Selected item" className="p-4 text-muted-foreground">
      Select a row to see what it is and how it comes back.
    </Card>
  )
}
