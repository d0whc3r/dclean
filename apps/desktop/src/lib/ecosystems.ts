/** The ecosystems of crates/core/src/rules/*.toml. Each one has a chart colour in tokens.css. */
const ECOSYSTEMS: Record<string, string> = {
  js: 'JavaScript',
  rust: 'Rust',
  go: 'Go',
  apple: 'Apple',
  python: 'Python',
  jvm: 'JVM',
  brew: 'Homebrew',
}

export function ecoName(ecosystem: string | null): string {
  if (ecosystem === null) {
    return 'Other'
  }
  return ECOSYSTEMS[ecosystem] ?? ecosystem
}

export function ecoColor(ecosystem: string | null): string {
  return ecosystem !== null && ecosystem in ECOSYSTEMS
    ? `var(--color-eco-${ecosystem})`
    : 'var(--color-mark-other)'
}

export const SAFETY_COLOR = {
  safe: 'var(--color-success)',
  caution: 'var(--color-primary)',
  dangerous: 'var(--color-destructive)',
} as const
