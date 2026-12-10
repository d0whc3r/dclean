import { Button } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { Link } from '@tanstack/react-router'
import { FolderOpen, FolderX, ListFilter } from 'lucide-react'
import type { ComponentProps } from 'react'

import { EmptyState } from '@/components/data'

import { FolderView } from './FolderView'

/** The explorer of a node that the last scan does not have, for example after a new scan. */
export function MissingFolder({
  message,
  title = 'This folder is not in the last scan',
}: {
  message: string
  title?: string
}) {
  return (
    <Card className="p-0">
      <EmptyState
        icon={FolderX}
        title={title}
        action={
          <Link to="/explorer" search={{}} className="text-foreground/80 underline">
            Back to the scan root
          </Link>
        }
      >
        {message}
      </EmptyState>
    </Card>
  )
}

/**
 * One folder of the explorer. A folder with no entry shows an empty state, because a treemap and
 * a list of nothing would show a blank view. When the folder has entries but the filter hides
 * each of them, `filtered` gives their count and the way to show them.
 */
export function ExplorerFolder({
  filtered,
  onUp,
  ...props
}: ComponentProps<typeof FolderView> & {
  filtered?: { total: number; onShowAll: () => void }
  onUp: () => void
}) {
  if (props.entries.length > 0) {
    return <FolderView {...props} />
  }
  if (filtered !== undefined && filtered.total > 0) {
    return (
      <Card className="p-0">
        <EmptyState
          icon={ListFilter}
          title="No build artifacts in this folder"
          action={
            <Button variant="outline" onClick={filtered.onShowAll}>
              Show all entries
            </Button>
          }
        >
          Artifacts only hides each of its {filtered.total} entries.
        </EmptyState>
      </Card>
    )
  }
  return (
    <Card className="p-0">
      <EmptyState
        icon={FolderOpen}
        title="This folder is empty"
        action={
          <Button variant="outline" onClick={onUp}>
            Up one level
          </Button>
        }
      >
        <span className="measured text-foreground/80">{props.here}</span> has no files or folders.
      </EmptyState>
    </Card>
  )
}
