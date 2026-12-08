import { relaunch } from '@tauri-apps/plugin-process'
import { check } from '@tauri-apps/plugin-updater'

import { isTauri } from './client.ts'

/** A newer release of the desktop app, from `latest.json` of the latest GitHub release. */
export interface AppUpdate {
  version: string
  /** Downloads and installs the release, then restarts the app. */
  install: () => Promise<void>
}

/** The newer release of the desktop app, or null. Always null under `dclean web`. */
export async function checkUpdate(): Promise<AppUpdate | null> {
  if (!isTauri()) {
    return null
  }
  const update = await check()
  if (update === null) {
    return null
  }
  return {
    version: update.version,
    install: async () => {
      await update.downloadAndInstall()
      await relaunch()
    },
  }
}
