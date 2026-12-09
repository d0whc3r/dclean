import type { Analysis, ScanDiff } from '@dclean/api'
import { Button, buttonVariants } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { Link } from '@tanstack/react-router'

import { formatBytes } from '@/lib/format'
import { useStartScan } from '@/lib/scan-actions'

import { periodTotal, type RuleSpace } from './chart-data'
import type { AnalysisForm } from './filters'
import { bestAction, grew } from './findings'

/** A large number with its name above and a line of context below. */
function Stat({ name, value, note }: { name: string; value: string; note: string }) {
  return (
    <div className="grid min-w-0 content-start gap-1">
      <dt className="text-sm text-muted-foreground">{name}</dt>
      <dd className="m-0 font-mono text-3xl leading-none tracking-tight tabular-nums">{value}</dd>
      <dd className="m-0 text-sm text-foreground/80">{note}</dd>
    </div>
  )
}

/** The best next action, as a sentence and a button that opens the view that does it. */
function NextAction({ data, artifactBytes }: { data: Analysis; artifactBytes: number }) {
  const scan = useStartScan()
  const action = bestAction(data, artifactBytes)
  if (action === null) {
    return (
      <div className="flex flex-wrap items-center gap-3">
        <p className="m-0">Nothing to clean now. Run a scan to find new artifacts.</p>
        <Button disabled={scan.isPending} onClick={() => scan.mutate(null)}>
          Scan again
        </Button>
      </div>
    )
  }
  return (
    <div className="flex flex-wrap items-center gap-3">
      <p className="m-0 min-w-0 wrap-anywhere">{action.text}</p>
      <Link
        to={action.to}
        search={action.search}
        className={buttonVariants({ variant: 'default' })}
      >
        {action.label}
      </Link>
    </div>
  )
}

/**
 * The answers at a glance: what can be freed now, what was freed, what grew, and what to do.
 * "Build artifacts" is the cleanable total of the scan, as the disk meter and the scan comparison
 * count it; the tool caches come on top.
 */
export function AnalysisSummary({
  data,
  diff,
  rules,
  form,
}: {
  data: Analysis
  diff: ScanDiff | undefined
  rules: readonly RuleSpace[] | undefined
  form: AnalysisForm
}) {
  const sum = (cache: boolean) =>
    (rules ?? []).filter((r) => r.cache === cache).reduce((total, r) => total + r.bytes, 0)
  const artifacts = sum(false)
  const caches = sum(true)
  const growth = grew(diff, form)
  return (
    <Card className="grid gap-5 p-4" aria-labelledby="analysis-summary-h">
      <h2 id="analysis-summary-h" className="sr-only">
        Summary
      </h2>
      <dl className="m-0 grid grid-cols-[repeat(3,minmax(0,1fr))] gap-6 narrow:grid-cols-1">
        <Stat
          name="Can be freed now"
          value={rules === undefined ? '…' : formatBytes(artifacts + caches)}
          note={spaceNote(rules, artifacts, caches)}
        />
        <Stat
          name="Freed in this period"
          value={formatBytes(data.freed_bytes)}
          note={
            data.cleanups === 0
              ? 'No cleanup in this period. Clean items in Cleanup.'
              : `${formatBytes(periodTotal(data.by_day).trashed_bytes)} of it is in the Trash until you empty it.`
          }
        />
        <Stat name="Grew since the last scan" value={growth.value} note={growth.note} />
      </dl>
      {rules !== undefined && <NextAction data={data} artifactBytes={artifacts} />}
    </Card>
  )
}

function spaceNote(rules: readonly RuleSpace[] | undefined, artifacts: number, caches: number) {
  if (rules === undefined) {
    return '…'
  }
  if (artifacts + caches === 0) {
    return 'Run a scan to see where the space is.'
  }
  return `${formatBytes(artifacts)} of build artifacts and ${formatBytes(caches)} in tool caches, in this scope.`
}
