import { ApiError, type ApiErrorKind } from '@dclean/api'

import { version } from '../../../../package.json'

/** What an error page says: what happened, what it means, and what to do. */
export interface ErrorCopy {
  title: string
  meaning: string
  action: string
}

const inTauri = '__TAURI_INTERNALS__' in window

const COPY: Record<ApiErrorKind, ErrorCopy> = {
  network: {
    title: 'Cannot reach dclean',
    meaning: 'The dclean core did not answer, so this page cannot show its results.',
    action: inTauri
      ? 'Restart dclean.'
      : 'Check that dclean web still runs in its terminal. If it stopped, start it again and open the new URL that it prints.',
  },
  session: {
    title: 'This session is not valid',
    meaning:
      'dclean web refused the session token. The token is missing, or it belongs to an earlier run of dclean web.',
    action:
      'Open the exact URL that dclean web printed, with its ?token= part. If you restarted dclean web, use the new URL.',
  },
  host: {
    title: 'This address is not allowed',
    meaning:
      'dclean web answers only at 127.0.0.1 or localhost. It refuses other host names, so a web page cannot reach it through a DNS name that it controls (DNS rebinding).',
    action: 'Open the URL that dclean web printed. It starts with http://127.0.0.1.',
  },
  'bad-request': {
    title: 'dclean refused the request',
    meaning: 'The app sent arguments that the dclean core does not accept.',
    action: 'Try again. If it fails again, copy the details and report the problem.',
  },
  'not-found': {
    title: 'dclean does not know this command',
    meaning: 'The app and the dclean core come from different versions.',
    action: 'Install dclean again, so that the app and the core match.',
  },
  server: {
    title: 'dclean could not do this',
    meaning: 'The dclean core tried the operation, and the operation failed.',
    action: 'Try again. If it fails again, copy the details and report the problem.',
  },
}

/** The copy of an error. An error of the app code, not of the core, takes `title`. */
export function describeError(error: unknown, title: string): ErrorCopy {
  if (error instanceof ApiError) {
    return COPY[error.kind]
  }
  return {
    title,
    meaning: 'Part of the app failed while it showed this.',
    action: 'Try again. If it fails again, copy the details and report the problem.',
  }
}

export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

/** The route of the hash history, such as `/cleanup`. */
export function currentRoute(): string {
  const route = window.location.hash.slice(1)
  return route === '' ? '/' : route
}

/** The text that "Copy details" puts on the clipboard. */
export function errorDetails(error: unknown, at: Date): string {
  const lines = [`dclean ${version}`, `Error: ${errorMessage(error)}`]
  if (error instanceof ApiError) {
    lines.push(`Kind: ${error.kind}`, `Command: ${error.command}`)
    if (error.status !== null) {
      lines.push(`Status: ${error.status}`)
    }
  } else if (error instanceof Error) {
    lines.push(`Type: ${error.name}`)
  }
  lines.push(
    `Route: ${currentRoute()}`,
    `Time: ${at.toISOString()}`,
    `App: ${inTauri ? 'desktop' : 'web'}, ${navigator.userAgent}`,
  )
  return lines.join('\n')
}

const logged = new WeakSet<object>()

/** Writes an error and its context to the console once, however often a boundary renders it. */
export function logOnce(error: unknown, context: string): void {
  if (typeof error === 'object' && error !== null) {
    if (logged.has(error)) {
      return
    }
    logged.add(error)
  }
  console.error(`dclean: ${context}`, error)
}
