const RUST_EDITION = '2024'

export default {
  '!(*.rs)': ['pnpm run lint:fix', 'pnpm run format'],
  '*.rs': [
    // Clippy compiles crates and cannot accept the staged file paths.
    () => 'pnpm run lint:rust:fix',
    `rustfmt --edition ${RUST_EDITION} --config skip_children=true`,
  ],
}
