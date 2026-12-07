import { defineConfig } from 'oxfmt'

import { qualityIgnores } from './.config/quality-ignores.ts'

export default defineConfig({
  ignorePatterns: qualityIgnores,
  semi: false,
  jsxSingleQuote: false,
  trailingComma: 'all',
  arrowParens: 'always',
  quoteProps: 'as-needed',
  objectWrap: 'preserve',
  bracketSpacing: true,
  htmlWhitespaceSensitivity: 'css',
  embeddedLanguageFormatting: 'auto',
  proseWrap: 'never',
  sortImports: {
    sortSideEffects: false,
  },
  sortPackageJson: {
    sortScripts: true,
  },
  sortTailwindcss: {
    stylesheet: './apps/desktop/src/index.css',
    functions: ['cn', 'cva'],
  },
})
