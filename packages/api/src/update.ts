import { relaunch } from '@tauri-apps/plugin-process'
import { check } from '@tauri-apps/plugin-updater'

import { api, isTranslocated, isTauri } from './client.ts'

/** A newer release that is installed and waits for a restart. */
export interface ReadyUpdate {
  version: string
  /** Starts the new version: a relaunch of the desktop app, or a restart of `dclean web`. */
  restart: () => Promise<void>
}

const RESTART_POLL_MS = 500
const RESTART_TIMEOUT_MS = 30_000

/**
 * Calls `onReady` once, when a newer release is installed. The desktop app downloads and installs
 * it here when `[update] auto` is on; under `dclean web` the server does that.
 */
export async function whenUpdateReady(onReady: (update: ReadyUpdate) => void): Promise<void> {
  if (isTauri()) {
    const { config } = await api.getConfig()
    // An old config without `[update]` takes the default, `auto = true`.
    if (config.update?.auto === false) {
      return
    }
    const update = await installDesktopUpdate()
    if (update) {
      onReady(update)
    }
    return
  }
  let done = false
  const ready = (version: string) => {
    if (!done) {
      done = true
      stop()
      onReady({ version, restart: restartWeb })
    }
  }
  // Subscribed before the status call, so an update that ends between the two is not missed.
  const stop = api.onUpdateReady(ready)
  const version = await api.updateStatus()
  if (version !== null) {
    ready(version)
  }
}

// Startup and the native menu can overlap. Keep the installed version until relaunch.
let pending: Promise<ReadyUpdate | null> | undefined

export async function installDesktopUpdate(): Promise<ReadyUpdate | null> {
  if (pending) {
    return pending
  }
  pending = checkDesktopUpdate()
  let installed = false
  try {
    const ready = await pending
    installed = ready !== null
    return ready
  } finally {
    if (!installed) {
      pending = undefined
    }
  }
}

async function checkDesktopUpdate(): Promise<ReadyUpdate | null> {
  const update = await check({ timeout: 30000 })
  if (!update) {
    return null
  }
  try {
    // macOS runs quarantined downloads from a read-only copy of the bundle.
    if (await isTranslocated()) {
      throw new Error(
        'macOS opened a read-only copy. Quit dclean, move dclean.app to Applications in Finder, then reopen it.',
      )
    }
    await update.downloadAndInstall()
    return { version: update.version, restart: relaunch }
  } finally {
    await update.close().catch((error: unknown) => {
      console.error('Cannot release the updater resource', error)
    })
  }
}

/** Restarts `dclean web`, waits until the new process answers, and reloads the page. */
async function restartWeb(): Promise<void> {
  await api.restartForUpdate()
  await reloadWhenRestarted(Date.now() + RESTART_TIMEOUT_MS)
}

async function reloadWhenRestarted(end: number): Promise<void> {
  if (Date.now() >= end) {
    throw new Error('dclean web did not answer after the restart')
  }
  await new Promise<void>((resolve) => {
    setTimeout(resolve, RESTART_POLL_MS)
  })
  // The old process answers with its version until the exec, the new one with null, and none
  // answers while the new one starts.
  const status = await api.updateStatus().catch(() => 'no answer')
  if (status === null) {
    window.location.reload()
    return
  }
  await reloadWhenRestarted(end)
}
