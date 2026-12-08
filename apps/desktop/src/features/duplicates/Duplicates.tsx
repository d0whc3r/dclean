import { api, type Duplicates as Found } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { useMutation, useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { Failure } from '@/components/Failure'
import { ViewHead } from '@/components/ViewHead'
import { formatBytes, formatCount } from '@/lib/format'
import { stateQuery } from '@/lib/section-queries'

import { DuplicateGroups, HardLinks } from './DuplicateGroups'
import { FindForm, type FindRequest } from './FindForm'

function wasted(found: Found): number {
  return found.groups.reduce((sum, g) => sum + g.len * (g.files.length - 1), 0)
}

/** Finds the groups of duplicate files under a folder, only when the user asks. */
export function Duplicates() {
  const root = useQuery(stateQuery).data?.root ?? ''
  const [request, setRequest] = useState<FindRequest | null>(null)
  const find = useMutation({
    mutationFn: ({ root: folder, references, minSize }: FindRequest) =>
      api.findDuplicates([folder], references, minSize),
  })
  const found = find.data
  return (
    <section aria-labelledby="duplicates-h" className="grid content-start gap-4">
      <ViewHead id="duplicates-h" title="Duplicates">
        {found === undefined
          ? 'Files with the same content under a folder. dclean reads them only when you ask, and moves only the copies you pick to the Trash.'
          : `${formatBytes(wasted(found))} in ${formatCount(found.groups.length)} groups of duplicate files. Pick the copies to move to the Trash; each group keeps one copy.`}
      </ViewHead>
      <FindForm
        root={root}
        pending={find.isPending}
        onFind={(next) => {
          setRequest(next)
          find.mutate(next)
        }}
      />
      {find.isError && (
        <Failure error={find.error} title="The search for duplicates failed" focus={false}>
          {request !== null && <Button onClick={() => find.mutate(request)}>Try again</Button>}
        </Failure>
      )}
      {found !== undefined && !find.isPending && (
        <>
          <DuplicateGroups key={find.submittedAt} found={found} />
          <HardLinks found={found} />
        </>
      )}
    </section>
  )
}
