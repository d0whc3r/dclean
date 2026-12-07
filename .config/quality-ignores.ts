import { readFileSync } from 'node:fs'

export const qualityIgnores = readFileSync(new URL('../.oxignore', import.meta.url), 'utf8')
  .split(/\r?\n/u)
  .filter(Boolean)
