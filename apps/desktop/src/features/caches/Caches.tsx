import type { CommandOutput } from '@dclean/api'
import { Card } from '@dclean/ui/components/card'
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { CommandConsole } from '@/components/CommandConsole'
import { ViewHead } from '@/components/ViewHead'
import { useClean, useRunCommand } from '@/features/cleanup/clean-actions'
import { throwWhenEmpty } from '@/lib/section-queries'

import { CacheTable, CachesPending, NoCaches } from './CacheTable'
import { cachesQuery } from './queries'

/** The global caches of package managers and build tools, outside the projects. */
export function Caches() {
  const caches = useQuery({ ...cachesQuery, throwOnError: throwWhenEmpty })
  const clean = useClean()
  const run = useRunCommand()
  const [output, setOutput] = useState<CommandOutput | null>(null)
  const busy = clean.isPending || run.isPending

  return (
    <section aria-labelledby="caches-h" className="grid content-start gap-4">
      <ViewHead id="caches-h" title="Tool caches">
        Global caches of package managers and build tools, outside your projects. When a tool has
        its own clean command, dclean runs it, because the tool knows what is still in use.
      </ViewHead>
      <Card className={caches.data?.length === 0 ? 'p-0' : 'p-4'}>
        {caches.isPending && <CachesPending />}
        {caches.data?.length === 0 && <NoCaches />}
        {caches.data !== undefined && caches.data.length > 0 && (
          <CacheTable
            caches={caches.data}
            busy={busy}
            onTrash={(path) => clean.mutate({ paths: [path], method: 'trash' })}
            onRun={(path) => run.mutate(path, { onSuccess: setOutput })}
          />
        )}
      </Card>
      <div aria-live="polite">{output !== null && <CommandConsole output={output} />}</div>
    </section>
  )
}
