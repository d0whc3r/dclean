import { type AppUpdate, checkUpdate } from '@dclean/api'
import { toast } from 'sonner'

import { logOnce } from '../../lib/errors'

/** Checks once for a newer desktop release, and offers it in a toast that stays until it is closed. */
export async function offerUpdate(): Promise<void> {
  try {
    const update = await checkUpdate()
    if (update === null) {
      return
    }
    toast(`dclean ${update.version} is available.`, {
      duration: Number.POSITIVE_INFINITY,
      action: {
        label: 'Install and restart',
        onClick: () => {
          void install(update)
        },
      },
    })
  } catch (error) {
    logOnce(error, 'checking for an update failed')
  }
}

async function install(update: AppUpdate): Promise<void> {
  try {
    await update.install()
  } catch (error) {
    logOnce(error, 'installing the update failed')
    toast('Cannot install the update. The log has the reason.')
  }
}
