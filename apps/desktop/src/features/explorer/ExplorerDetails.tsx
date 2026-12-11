import { Button } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { SafetyBadge } from '@dclean/ui/patterns/safety'

import { PathText, RuleCell } from '@/components/data'
import { GitStateNote } from '@/components/GitState'
import { formatBytes, formatCount, splitPath, sumCleanable } from '@/lib/format'

import { READ_ONLY, type EntryAction } from './entry-actions'
import type { EntryInfo } from './findings'

/** The longest list of findings in the panel; Show in Cleanup lists them all. */
const MAX_FINDINGS = 20

/** The size, the findings, and the actions of the selected entry, like the Cleanup inspector. */
export function ExplorerDetails({
  info,
  actions,
  readOnly,
}: {
  info: EntryInfo
  actions: EntryAction[]
  readOnly: boolean
}) {
  const { entry, path, findings } = info
  return (
    <Card role="region" aria-label="Selected entry" className="grid gap-3 p-4">
      <div>
        <p className="font-mono text-2xl leading-none tracking-[-0.03em]">
          {formatBytes(entry.size)}
        </p>
        <p className="mt-2">
          <PathText path={path} />
        </p>
      </div>
      {!readOnly && <GitStateNote path={path} />}
      {findings.length === 0 ? (
        <p className="text-muted-foreground">
          No findings in this {entry.is_dir ? 'folder' : 'file'}.
        </p>
      ) : (
        <>
          <p>
            <span className="measured">{formatBytes(sumCleanable(findings))}</span> cleanable in{' '}
            <span className="measured">{formatCount(findings.length)}</span>{' '}
            {findings.length === 1 ? 'finding' : 'findings'}
          </p>
          <ul aria-label="Findings" className="grid gap-1.5">
            {findings.slice(0, MAX_FINDINGS).map((candidate) => (
              <li
                key={candidate.path}
                className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-2 gap-y-1 rounded-lg border bg-muted px-3 py-2"
              >
                <PathText path={candidate.path.slice(path.length + 1) || splitPath(path).name} />
                <span className="text-right measured">{formatBytes(candidate.size)}</span>
                <RuleCell ecosystem={candidate.ecosystem}>{candidate.rule_name}</RuleCell>
                <SafetyBadge safety={candidate.safety} className="justify-self-end" />
              </li>
            ))}
          </ul>
          {findings.length > MAX_FINDINGS && (
            <p className="text-xs text-muted-foreground">
              {formatCount(findings.length - MAX_FINDINGS)} more: Show in Cleanup lists them all.
            </p>
          )}
        </>
      )}
      <hr className="m-0 border-0 border-t" />
      {readOnly ? (
        <p role="note" className="text-sm text-muted-foreground">
          {READ_ONLY}, so it has no actions.
        </p>
      ) : (
        <div className="grid gap-1">
          {actions.map((action) => (
            <Button
              key={action.label}
              variant={action.primary === true ? 'default' : 'ghost'}
              size="sm"
              className="w-full justify-start"
              disabled={action.off !== undefined}
              title={action.off}
              onClick={action.run}
            >
              <action.icon aria-hidden="true" />
              {action.label}
            </Button>
          ))}
        </div>
      )}
    </Card>
  )
}
