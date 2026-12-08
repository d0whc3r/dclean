// The errors of the client: what failed, with the kind, the HTTP status, and the command.

/** The message of an `AppError { message }`, of a plain string, or of anything else. */
export function messageOf(error: unknown): string {
  if (typeof error === 'string') {
    return error
  }
  if (typeof error === 'object' && error !== null && 'message' in error) {
    return String(error.message)
  }
  return 'dclean failed with an unknown error'
}

/**
 * What failed: `network` (no answer), `session` (401, a missing or old token), `host` (403, a
 * foreign Host header), `bad-request` (400), `not-found` (404, an unknown command), or `server`
 * (the operation failed).
 */
export type ApiErrorKind = 'network' | 'session' | 'host' | 'bad-request' | 'not-found' | 'server'

/** A failed call of the client. It is an `Error`, with the kind, the HTTP status, and the command. */
export class ApiError extends Error {
  override name = 'ApiError'
  readonly kind: ApiErrorKind
  /** The HTTP status, or null for Tauri and for a request that got no answer. */
  readonly status: number | null
  readonly command: string

  constructor(init: {
    kind: ApiErrorKind
    message: string
    command: string
    status?: number | null
    cause?: unknown
  }) {
    super(init.message, { cause: init.cause })
    this.kind = init.kind
    this.status = init.status ?? null
    this.command = init.command
  }
}

export function kindOf(status: number): ApiErrorKind {
  switch (status) {
    case 400:
      return 'bad-request'
    case 401:
      return 'session'
    case 403:
      return 'host'
    case 404:
      return 'not-found'
    default:
      return 'server'
  }
}
