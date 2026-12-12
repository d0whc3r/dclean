import {
  installDesktopUpdate,
  isTauri,
  onUpdateMenu,
  type ReadyUpdate,
  whenUpdateReady,
} from '@dclean/api'
import { toast } from 'sonner'

import { logOnce } from '../../lib/errors'

const UPDATE_TOAST = 'desktop-update'

export function watchUpdateMenu() {
  if (!isTauri()) {
    return
  }
  const stop = listenForUpdates()
  return () => {
    void (async () => (await stop)?.())()
  }
}

async function listenForUpdates() {
  try {
    return await onUpdateMenu(() => {
      void manualUpdate()
    })
  } catch (error) {
    logOnce(error, 'cannot listen for update requests')
    toast('Cannot start the update menu. Restart dclean.')
    return null
  }
}

async function manualUpdate(): Promise<void> {
  toast('Checking for updates…', { id: UPDATE_TOAST, duration: Number.POSITIVE_INFINITY })
  try {
    const ready = await installDesktopUpdate()
    if (ready) {
      offerRestart(ready)
    } else {
      toast('dclean is up to date.', { id: UPDATE_TOAST, duration: 6000 })
    }
  } catch (error) {
    updateFailed(error)
  }
}

function updateFailed(error: unknown) {
  logOnce(error, 'the update failed')
  toast('Cannot update dclean', {
    id: UPDATE_TOAST,
    duration: Number.POSITIVE_INFINITY,
    description: error instanceof Error ? error.message : String(error),
  })
}

/** Offers a restart in a toast that stays until it is closed, once a newer release is installed. */
export async function offerUpdate(): Promise<void> {
  try {
    await whenUpdateReady(offerRestart)
  } catch (error) {
    if (isTauri()) {
      updateFailed(error)
    } else {
      logOnce(error, 'the automatic update failed')
    }
  }
}

function offerRestart(update: ReadyUpdate): void {
  toast(`dclean ${update.version} is ready.`, {
    id: UPDATE_TOAST,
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
