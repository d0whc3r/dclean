import { Badge } from '@dclean/ui/components/badge'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@dclean/ui/components/tabs'
import { useQuery } from '@tanstack/react-query'
import { useState, type ReactNode } from 'react'

import { formatCount } from '@/lib/format'

import { worktreesQuery } from './queries'
import { Worktrees } from './Worktrees'

type View = 'artifacts' | 'worktrees'

function TabLabel({ label, count }: { label: string; count: number }) {
  return (
    <>
      {label}
      <Badge variant="secondary" className="measured">
        {formatCount(count)}
      </Badge>
    </>
  )
}

/**
 * The build artifacts and, for a local scan, the linked worktrees in a second tab, so each list
 * has the height of the window. An imported scan has no worktrees, so it shows the artifacts only.
 */
export function CleanupTabs({
  local,
  artifacts,
  count,
}: {
  local: boolean
  artifacts: ReactNode
  /** The number of build artifacts. */
  count: number
}) {
  const worktrees = useQuery({ ...worktreesQuery, enabled: local }).data ?? []
  const [view, setView] = useState<View>('artifacts')
  if (!local) {
    return artifacts
  }
  return (
    <Tabs value={view} onValueChange={(value: View) => setView(value)} className="gap-4">
      <TabsList variant="line" aria-label="Cleanup lists" activateOnFocus>
        <TabsTrigger value="artifacts">
          <TabLabel label="Build artifacts" count={count} />
        </TabsTrigger>
        <TabsTrigger value="worktrees">
          <TabLabel label="Worktrees" count={worktrees.length} />
        </TabsTrigger>
      </TabsList>
      <TabsContent value="artifacts">{artifacts}</TabsContent>
      <TabsContent value="worktrees">
        <Worktrees />
      </TabsContent>
    </Tabs>
  )
}
