import {
  api,
  installDesktopUpdate,
  isTauri,
  onUpdateMenu,
  type ReadyUpdate,
  type UpdateProgress,
  whenUpdateReady,
} from '@dclean/api'
import { toast } from 'sonner'

import { logOnce } from '../../lib/errors'
import { formatBytes } from '../../lib/format'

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
    toast.error('Cannot start the update menu. Restart dclean.')
    return null
  }
}

function showProgress(progress: UpdateProgress, showChecking: boolean): void {
  if (progress.phase === 'checking') {
    if (showChecking) {
      toast.loading('Checking for updates…', {
        id: UPDATE_TOAST,
        duration: Number.POSITIVE_INFINITY,
        description: undefined,
      })
    }
    return
  }
  if (progress.phase === 'downloading') {
    if (progress.total !== null && progress.total > 0) {
      const pct = Math.min(100, Math.round((progress.downloaded / progress.total) * 100))
      toast.loading(`Downloading dclean ${progress.version}… ${pct}%`, {
        id: UPDATE_TOAST,
        duration: Number.POSITIVE_INFINITY,
        description: `${formatBytes(progress.downloaded)} of ${formatBytes(progress.total)}`,
      })
    } else {
      toast.loading(`Downloading dclean ${progress.version}…`, {
        id: UPDATE_TOAST,
        duration: Number.POSITIVE_INFINITY,
        description: progress.downloaded > 0 ? formatBytes(progress.downloaded) : undefined,
      })
    }
    return
  }
  toast.loading(`Installing dclean ${progress.version}…`, {
    id: UPDATE_TOAST,
    duration: Number.POSITIVE_INFINITY,
    description: undefined,
  })
}

async function currentVersion(): Promise<string | null> {
  try {
    const state = await api.getState()
    return state.version
  } catch {
    return null
  }
}

async function manualUpdate(): Promise<void> {
  showProgress({ phase: 'checking' }, true)
  try {
    const ready = await installDesktopUpdate((progress) => showProgress(progress, true))
    if (ready) {
      offerRestart(ready)
    } else {
      const version = await currentVersion()
      toast.info('dclean is up to date.', {
        id: UPDATE_TOAST,
        duration: 6000,
        description:
          version === null
            ? 'No newer release is available.'
            : `You are running the latest version (v${version}).`,
      })
    }
  } catch (error) {
    updateFailed(error)
  }
}

function updateFailed(error: unknown) {
  logOnce(error, 'the update failed')
  toast.error('Cannot update dclean', {
    id: UPDATE_TOAST,
    duration: Number.POSITIVE_INFINITY,
    description: error instanceof Error ? error.message : String(error),
  })
}

/** Offers a restart in a toast that stays until it is closed, once a newer release is installed. */
export async function offerUpdate(): Promise<void> {
  try {
    await whenUpdateReady(offerRestart, (progress) => showProgress(progress, false))
  } catch (error) {
    if (isTauri()) {
      updateFailed(error)
    } else {
      logOnce(error, 'the automatic update failed')
    }
  }
}

function offerRestart(update: ReadyUpdate): void {
  toast.success(`dclean ${update.version} is ready.`, {
    id: UPDATE_TOAST,
    duration: Number.POSITIVE_INFINITY,
    description: 'Restart dclean to apply the update.',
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
    toast.error('Cannot restart now. The log has the reason.')
    offerRestart(update)
  }
}
