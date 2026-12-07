import { Card } from '@dclean/ui/components/card'
import type { ReactNode } from 'react'

import { Failure } from '@/components/Failure'

/**
 * The whole window when the shell cannot show: the core does not answer, the session of
 * `dclean web` is not valid, or the shell itself failed. The copy follows the kind of the error.
 */
export function Unreachable({ error, children }: { error: unknown; children: ReactNode }) {
  return (
    <main className="grid min-h-dvh place-items-center p-6">
      <Card className="w-full max-w-xl p-6">
        <Failure error={error} title="dclean failed to start" focus>
          {children}
        </Failure>
      </Card>
    </main>
  )
}
