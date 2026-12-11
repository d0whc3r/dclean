import { type ReadyUpdate, whenUpdateReady } from '@dclean/api'
import { toast } from 'sonner'

import { logOnce } from '../../lib/errors'

/** Offers a restart in a toast that stays until it is closed, once a newer release is installed. */
export async function offerUpdate(): Promise<void> {
  try {
    await whenUpdateReady(offerRestart)
  } catch (error) {
    logOnce(error, 'the automatic update failed')
  }
}

function offerRestart(update: ReadyUpdate): void {
  toast(`dclean ${update.version} is ready.`, {
    duration: Number.POSITIVE_INFINITY,
    action: {
      label: 'Restart',
      onClick: () => {
        void restart(update)
      },
    },
  })
}

/** A refused restart, such as during a scan, offers the restart again. */
async function restart(update: ReadyUpdate): Promise<void> {
  try {
    await update.restart()
  } catch (error) {
    logOnce(error, 'the restart after the update failed')
    toast('Cannot restart now. The log has the reason.')
    offerRestart(update)
  }
}
