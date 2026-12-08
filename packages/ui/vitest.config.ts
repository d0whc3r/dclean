import { defineConfig } from 'vitest/config'

// Vitest reads a CSS file as an empty string unless css.include names it; src/theme.test.ts reads
// tokens.css as text.
export default defineConfig({ test: { css: { include: [/tokens\.css/u] } } })
