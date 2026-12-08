import type { Candidate } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { Skeleton } from '@dclean/ui/components/skeleton'
import { useQuery } from '@tanstack/react-query'
import { TriangleAlert } from 'lucide-react'

import { StateBlock } from '@/components/data'
import { PartialResults } from '@/features/cleanup/PartialResults'
import { useStartScan } from '@/lib/scan-actions'
import { stateQuery } from '@/lib/section-queries'

/**
 * A section without scan results: a running scan, a failed or cancelled one, or none yet. While a
 * scan runs, a section that passes `candidates` shows them as read-only previews.
 */
export function NoScan({ candidates }: { candidates?: Candidate[] }) {
  const state = useQuery(stateQuery).data
  const start = useStartScan()

  if (state?.scanning === true && candidates !== undefined) {
    return <PartialResults candidates={candidates} />
  }
  if (state?.scanning === true) {
    return (
      <Card className="p-0">
        <StateBlock>
          <p className="text-muted-foreground">Scanning. The results appear when the scan ends.</p>
          <Skeleton className="h-9 w-full" />
          <Skeleton className="h-9 w-full" />
          <Skeleton className="h-9 w-full" />
        </StateBlock>
      </Card>
    )
  }
  if (state?.error != null) {
    return (
      <Card className="p-0">
        <StateBlock role="alert">
          <TriangleAlert aria-hidden="true" className="size-6 text-destructive" />
          <h1 className="text-lg">The scan stopped</h1>
          <p className="measured wrap-anywhere text-muted-foreground">{state.error}</p>
          <p className="text-foreground/80">
            dclean has no results to show. Scan again, or choose another folder in the top bar.
          </p>
          <Button
            variant="default"
            disabled={start.isPending}
            onClick={() => start.mutate(state.root)}
          >
            Scan again
          </Button>
        </StateBlock>
      </Card>
    )
  }
  if (state?.outcome === 'cancelled') {
    return (
      <Card className="p-0">
        <StateBlock role="status">
          <h1 className="text-lg">The scan was cancelled</h1>
          <p className="text-muted-foreground">
            dclean keeps no results of a cancelled scan. Scan again to see what you can clean.
          </p>
          <Button
            variant="default"
            disabled={start.isPending}
            onClick={() => start.mutate(state.root)}
          >
            Scan again
          </Button>
        </StateBlock>
      </Card>
    )
  }
  return (
    <Card className="p-0">
      <StateBlock>
        <h1 className="text-lg">No scan yet</h1>
        <p className="text-muted-foreground">
          dclean scans the folder, measures each folder, and finds the build artifacts and caches
          that it can clean.
        </p>
        <Button
          variant="default"
          disabled={start.isPending}
          onClick={() => start.mutate(state?.root ?? null)}
        >
          Scan <span className="measured">{state?.root}</span>
        </Button>
      </StateBlock>
    </Card>
  )
}

/** A section while its data loads: the skeleton rows of the mockup. */
export function SectionPending({ label = 'Loading' }: { label?: string }) {
  return (
    <Card className="p-0">
      <StateBlock role="status">
        <p className="text-muted-foreground">{label}</p>
        <Skeleton className="h-9 w-full" />
        <Skeleton className="h-9 w-full" />
        <Skeleton className="h-9 w-full" />
        <Skeleton className="h-9 w-full" />
      </StateBlock>
    </Card>
  )
}
