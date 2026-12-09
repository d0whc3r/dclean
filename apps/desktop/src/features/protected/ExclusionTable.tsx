import type { ExclusionEntry } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Card, CardContent } from '@dclean/ui/components/card'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@dclean/ui/components/table'
import { ListFilter, ShieldCheck } from 'lucide-react'

import { EmptyState, PathText } from '@/components/data'

import { type Change, KIND_LABEL, other, SCOPE, STATE_LABEL } from './exclusions'

interface RowProps {
  busy: boolean
  onEdit: (entry: ExclusionEntry) => void
  onChange: (change: Change) => void
}

/** The saved paths that the filters keep, with Edit, the swap of kind, and Remove. */
export function ExclusionTable({
  entries,
  saved,
  ...props
}: RowProps & { entries: ExclusionEntry[]; saved: number }) {
  return (
    <Card className="p-0">
      <CardContent className="p-0">
        {entries.length === 0 ? (
          <EmptyState
            icon={saved === 0 ? ShieldCheck : ListFilter}
            title={saved === 0 ? 'Nothing is protected or ignored' : 'No path matches the filters'}
          >
            {saved === 0
              ? 'Add a path above, or use Protect or Ignore in Cleanup.'
              : 'Clear the filters to see every path.'}
          </EmptyState>
        ) : (
          <Rows entries={entries} {...props} />
        )}
      </CardContent>
    </Card>
  )
}

function Rows({ entries, ...props }: RowProps & { entries: ExclusionEntry[] }) {
  return (
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>Path</TableHead>
          <TableHead>Kind</TableHead>
          <TableHead>Scope</TableHead>
          <TableHead>State</TableHead>
          <TableHead>
            <span className="sr-only">Actions</span>
          </TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {entries.map((entry) => (
          <Row key={`${entry.kind} ${entry.path}`} entry={entry} {...props} />
        ))}
      </TableBody>
    </Table>
  )
}

function Row({ entry, busy, onEdit, onChange }: RowProps & { entry: ExclusionEntry }) {
  const from = { path: entry.path, kind: entry.kind }
  const swapped = other(entry.kind)
  return (
    <TableRow>
      <TableCell className="w-full max-w-0">
        <PathText path={entry.path} />
        {entry.covered_by !== null && (
          <p className="text-xs text-muted-foreground">
            Also covered by the protected folder {entry.covered_by}
          </p>
        )}
      </TableCell>
      <TableCell>{KIND_LABEL[entry.kind]}</TableCell>
      <TableCell className="text-muted-foreground">{SCOPE[entry.kind]}</TableCell>
      <TableCell className={entry.state === 'present' ? undefined : 'text-destructive'}>
        {STATE_LABEL[entry.state]}
      </TableCell>
      <TableCell>
        <div className="flex justify-end gap-1">
          <Button variant="ghost" size="sm" disabled={busy} onClick={() => onEdit(entry)}>
            Edit
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => onChange({ from, to: { path: entry.path, kind: swapped } })}
          >
            Make {KIND_LABEL[swapped].toLowerCase()}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            aria-label={`Remove ${entry.path}`}
            onClick={() => onChange({ from, to: null })}
          >
            Remove
          </Button>
        </div>
      </TableCell>
    </TableRow>
  )
}
