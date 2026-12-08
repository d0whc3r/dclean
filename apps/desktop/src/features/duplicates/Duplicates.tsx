import { api, type Duplicates as Found, type PausedDuplicates } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Failure } from '@/components/Failure'
import { ViewHead } from '@/components/ViewHead'
import { formatBytes, formatCount } from '@/lib/format'
import { stateQuery } from '@/lib/section-queries'

import { DuplicateGroups, HardLinks } from './DuplicateGroups'
import { FindForm, type FindRequest, type SearchControls } from './FindForm'

function wasted(found: Found): number {
  return found.groups.reduce((sum, g) => sum + g.len * (g.files.length - 1), 0)
}

const PAUSED_KEY = ['paused-duplicates']

/** The search for duplicates: find or resume it, pause it, cancel it, and how it ended. */
function useSearch() {
  const queryClient = useQueryClient()
  const paused = useQuery({ queryKey: PAUSED_KEY, queryFn: () => api.pausedDuplicates() })
  const setPaused = (next: PausedDuplicates | null) => queryClient.setQueryData(PAUSED_KEY, next)
  const [cancelled, setCancelled] = useState(false)
  const pause = useMutation({ mutationFn: () => api.pauseDuplicates() })
  const cancel = useMutation({
    mutationFn: () => api.cancelDuplicates(),
    onSuccess: () => {
      setPaused(null)
      setCancelled(true)
    },
  })
  const find = useMutation({
    mutationFn: ({ request, resume }: { request: FindRequest; resume: boolean }) =>
      (resume ? api.resumeDuplicates : api.findDuplicates)(
        [request.root],
        request.references,
        request.minSize,
      ),
    onMutate: ({ resume }) => {
      pause.reset()
      cancel.reset()
      setCancelled(false)
      if (!resume) {
        setPaused(null)
      }
    },
    onSuccess: (search) => {
      setPaused(search.state === 'paused' ? search.paused : null)
      setCancelled(search.state === 'cancelled')
    },
  })
  const asked = pause.isSuccess || cancel.isSuccess
  const controls: SearchControls = {
    paused: paused.data ?? null,
    onResume: (request) => find.mutate({ request, resume: true }),
    onPause: () => pause.mutate(),
    onCancel: () => cancel.mutate(),
    stopping: (find.isPending && asked) || pause.isPending || cancel.isPending,
  }
  const search = find.isPending ? undefined : find.data
  return {
    find,
    controls,
    ready: !paused.isPending,
    found: search?.state === 'finished' ? search.found : undefined,
    cancelled: cancelled && !find.isPending,
    stopError: pause.error ?? cancel.error ?? paused.error,
  }
}

/**
 * Finds the groups of duplicate files under a folder, only when the user asks. A running search can
 * pause, also across a restart, and resume. A link can name the folder, such as Find duplicates here
 * in the Explorer.
 */
export function Duplicates({ linked }: { linked?: string }) {
  const root = useQuery(stateQuery).data?.root ?? ''
  const { find, controls, ready, found, cancelled, stopError } = useSearch()
  const request = find.variables?.request
  return (
    <section aria-labelledby="duplicates-h" className="grid content-start gap-4">
      <ViewHead id="duplicates-h" title="Duplicates">
        {found === undefined
          ? 'Files with the same content under a folder. dclean reads them only when you ask, and moves only the copies you pick to the Trash.'
          : `${formatBytes(wasted(found))} in ${formatCount(found.groups.length)} groups of duplicate files. Pick the copies to move to the Trash; each group keeps one copy.`}
      </ViewHead>
      {ready && (
        <FindForm
          root={root}
          folder={linked}
          pending={find.isPending}
          onFind={(next) => find.mutate({ request: next, resume: false })}
          controls={controls}
        />
      )}
      {cancelled && (
        <p role="status" className="text-sm text-muted-foreground">
          The search was cancelled. Find duplicates to start again.
        </p>
      )}
      {find.isError && request !== undefined && (
        <Failure error={find.error} title="The search for duplicates failed" focus={false}>
          <Button onClick={() => find.mutate({ request, resume: false })}>
            {find.variables?.resume ? 'New search' : 'Try again'}
          </Button>
        </Failure>
      )}
      {stopError !== null && (
        <Failure
          error={stopError}
          title="The search for duplicates cannot stop or resume"
          focus={false}
        >
          {null}
        </Failure>
      )}
      {found !== undefined && (
        <>
          <DuplicateGroups key={find.submittedAt} found={found} />
          <HardLinks found={found} />
        </>
      )}
    </section>
  )
}
