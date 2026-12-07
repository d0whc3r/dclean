import { configs as sonarjsConfigs } from 'eslint-plugin-sonarjs'
import { defineConfig, type DummyRuleMap } from 'oxlint'

import { qualityIgnores } from './.config/quality-ignores.ts'

// SonarJS types its preset with ESLint, which Oxlint does not need at runtime.
// oxlint-disable-next-line typescript/no-unsafe-type-assertion
const sonarRecommended = sonarjsConfigs.recommended as { rules: DummyRuleMap }

const MAX_MODULE_LINES = 300
const MAX_FUNCTION_LINES = 100
const MAX_PARAMETERS = 4
const MAX_BLOCK_DEPTH = 4
const MAX_CALLBACK_DEPTH = 3
const MAX_COMPLEXITY = 15
const MAX_JSX_DEPTH = 8
const FRONTEND_FILES = ['apps/desktop/src/**/*.{ts,tsx}', 'packages/*/src/**/*.{ts,tsx}']
const TEST_FILES = ['**/*.test.{ts,tsx}', '**/test/**/*.{ts,tsx}']

export default defineConfig({
  ignorePatterns: qualityIgnores,
  options: {
    maxWarnings: 0,
    typeAware: true,
    typeCheck: true,
    reportUnusedDisableDirectives: 'error',
  },
  plugins: [
    'eslint',
    'typescript',
    'unicorn',
    'oxc',
    'react',
    'jsx-a11y',
    'import',
    'promise',
    'node',
  ],
  jsPlugins: ['eslint-plugin-sonarjs'],
  categories: {
    correctness: 'error',
    suspicious: 'error',
    perf: 'error',
    pedantic: 'error',
    style: 'off',
    restriction: 'off',
    nursery: 'off',
  },
  env: {
    builtin: true,
    browser: true,
  },
  settings: {
    'jsx-a11y': {
      components: { Button: 'button', Checkbox: 'input', Select: 'select' },
    },
  },
  rules: {
    ...sonarRecommended.rules,
    // Oxlint already runs the rule of the same name, or eslint/no-unused-vars for unused-import.
    'sonarjs/no-unused-vars': 'off',
    'sonarjs/unused-import': 'off',
    'sonarjs/no-fallthrough': 'off',
    'sonarjs/no-control-regex': 'off',
    'sonarjs/no-invalid-regexp': 'off',
    'sonarjs/no-empty-character-class': 'off',
    'sonarjs/no-misleading-character-class': 'off',
    'sonarjs/no-delete-var': 'off',
    'sonarjs/no-useless-catch': 'off',
    'sonarjs/code-eval': 'off',
    'sonarjs/no-parameter-reassignment': 'off',
    'sonarjs/function-inside-loop': 'off',
    'sonarjs/no-primitive-wrappers': 'off',
    'sonarjs/constructor-for-side-effects': 'off',
    'sonarjs/prefer-default-last': 'off',
    // typescript/no-floating-promises accepts void as the mark of an intentionally unawaited promise.
    'sonarjs/void-use': 'off',
    'sonarjs/cognitive-complexity': ['error', MAX_COMPLEXITY],
    // Off in the recommended profile. They catch dead and convoluted code that generated code leaves.
    'sonarjs/no-commented-code': 'error',
    'sonarjs/no-collapsible-if': 'error',
    'sonarjs/prefer-immediate-return': 'error',
    'sonarjs/no-nested-switch': 'error',
    'sonarjs/expression-complexity': 'error',
    'eslint/curly': ['error', 'all'],
    'eslint/eqeqeq': ['error', 'always', { null: 'ignore' }],
    'eslint/no-var': 'error',
    'eslint/prefer-const': 'error',
    'eslint/object-shorthand': 'error',
    'eslint/prefer-template': 'error',
    'eslint/no-else-return': 'error',
    'eslint/default-case-last': 'error',
    'eslint/no-param-reassign': 'error',
    'eslint/no-return-assign': 'error',
    'eslint/no-multi-assign': 'error',
    'eslint/no-sequences': 'error',
    'eslint/no-nested-ternary': 'error',
    'eslint/no-lonely-if': 'error',
    'eslint/no-implicit-coercion': 'error',
    'eslint/no-alert': 'error',
    'eslint/no-eval': 'error',
    'eslint/no-implied-eval': 'error',
    'eslint/no-console': ['error', { allow: ['warn', 'error'] }],
    'eslint/no-unused-vars': [
      'error',
      { argsIgnorePattern: '^_', caughtErrorsIgnorePattern: '^_', ignoreRestSiblings: true },
    ],
    'eslint/max-lines': [
      'error',
      { max: MAX_MODULE_LINES, skipBlankLines: true, skipComments: true },
    ],
    'eslint/max-lines-per-function': [
      'error',
      { max: MAX_FUNCTION_LINES, skipBlankLines: true, skipComments: true },
    ],
    'eslint/max-params': ['error', MAX_PARAMETERS],
    'eslint/max-depth': ['error', MAX_BLOCK_DEPTH],
    'eslint/max-nested-callbacks': ['error', MAX_CALLBACK_DEPTH],
    'eslint/complexity': ['error', MAX_COMPLEXITY],
    'typescript/consistent-type-imports': [
      'error',
      { prefer: 'type-imports', fixStyle: 'inline-type-imports' },
    ],
    'typescript/no-explicit-any': 'error',
    'typescript/ban-ts-comment': [
      'error',
      { 'ts-expect-error': 'allow-with-description', minimumDescriptionLength: 10 },
    ],
    'typescript/no-import-type-side-effects': 'error',
    'typescript/no-useless-empty-export': 'error',
    'typescript/no-unnecessary-type-constraint': 'error',
    'typescript/no-inferrable-types': 'error',
    'typescript/no-empty-object-type': 'error',
    'typescript/no-require-imports': 'error',
    'typescript/no-namespace': ['error', { allowDeclarations: true }],
    'typescript/no-non-null-assertion': 'error',
    'typescript/no-unsafe-assignment': 'error',
    'typescript/no-unsafe-argument': 'error',
    'typescript/no-unsafe-call': 'error',
    'typescript/no-unsafe-member-access': 'error',
    'typescript/no-unsafe-return': 'error',
    'typescript/no-unsafe-type-assertion': 'error',
    'typescript/no-unnecessary-type-assertion': 'error',
    'typescript/no-floating-promises': 'error',
    'typescript/no-misused-promises': 'error',
    'typescript/await-thenable': 'error',
    'typescript/only-throw-error': [
      'error',
      {
        allow: [
          {
            from: 'package',
            name: ['NotFoundError', 'Redirect'],
            package: '@tanstack/router-core',
          },
        ],
        allowThrowingAny: false,
        allowThrowingUnknown: false,
      },
    ],
    'typescript/prefer-promise-reject-errors': 'error',
    'typescript/restrict-plus-operands': 'error',
    'typescript/restrict-template-expressions': 'error',
    'typescript/switch-exhaustiveness-check': 'error',
    // The compiler checks return paths, including exhaustive switches.
    'typescript/consistent-return': 'off',
    'typescript/prefer-as-const': 'error',
    'typescript/prefer-for-of': 'error',
    'typescript/prefer-optional-chain': 'error',
    'typescript/prefer-function-type': 'error',
    'typescript/consistent-generic-constructors': 'error',
    'typescript/no-confusing-void-expression': ['error', { ignoreArrowShorthand: true }],
    'typescript/prefer-readonly-parameter-types': 'off',
    'typescript/strict-boolean-expressions': ['error', { allowNullableString: true }],
    'react/react-in-jsx-scope': 'off',
    'react/rules-of-hooks': 'error',
    'react/exhaustive-deps': 'error',
    'react/no-array-index-key': 'error',
    'react/no-unstable-nested-components': 'error',
    'react/jsx-no-constructed-context-values': 'error',
    'react/jsx-no-useless-fragment': 'error',
    'react/jsx-boolean-value': 'error',
    'react/jsx-curly-brace-presence': 'error',
    'react/jsx-fragments': 'error',
    'react/self-closing-comp': 'error',
    'react/no-danger': 'error',
    'react/jsx-max-depth': ['error', { max: MAX_JSX_DEPTH }],
    'react/only-export-components': ['error', { allowConstantExport: true }],
    // A live-region status is not necessarily a computed output.
    'jsx-a11y/prefer-tag-over-role': 'off',
    'import/first': 'error',
    'import/no-amd': 'error',
    'import/no-commonjs': 'error',
    'import/no-cycle': 'error',
    'import/no-duplicates': 'error',
    'import/no-self-import': 'error',
    'import/no-mutable-exports': 'error',
    'import/no-empty-named-blocks': 'error',
    'import/no-absolute-path': 'error',
    'import/no-unassigned-import': ['error', { allow: ['**/*.css'] }],
    'promise/catch-or-return': 'error',
    'promise/param-names': 'error',
    'promise/prefer-await-to-then': 'error',
    'promise/prefer-catch': 'error',
    'promise/no-nesting': 'error',
    'node/no-path-concat': 'error',
    'unicorn/error-message': 'error',
    'unicorn/throw-new-error': 'error',
    'unicorn/prefer-node-protocol': 'error',
    'unicorn/prefer-object-from-entries': 'error',
    'unicorn/prefer-structured-clone': 'error',
    'unicorn/prefer-optional-catch-binding': 'error',
    // An ID lookup does not need CSS selector parsing.
    'unicorn/prefer-query-selector': 'off',
    'oxc/no-const-enum': 'error',
  },
  overrides: [
    {
      files: FRONTEND_FILES,
      rules: {
        'import/no-nodejs-modules': 'error',
      },
    },
    {
      files: FRONTEND_FILES,
      // client.ts is the one module that talks to the Rust core, over Tauri IPC or HTTP.
      excludeFiles: ['packages/api/src/client.ts'],
      rules: {
        'eslint/no-restricted-imports': [
          'error',
          {
            patterns: [
              {
                group: ['@tauri-apps/api', '@tauri-apps/api/*'],
                message: 'Use the api client of @dclean/api instead of raw Tauri IPC.',
              },
            ],
          },
        ],
      },
    },
    {
      files: TEST_FILES,
      // Tests use fixed fixture paths, URLs, and patterns, so no untrusted input reaches them.
      rules: {
        'sonarjs/publicly-writable-directories': 'off',
        'sonarjs/no-clear-text-protocols': 'off',
        'sonarjs/super-linear-regex': 'off',
      },
    },
    {
      files: ['**/*.config.ts', '.config/**/*.ts', '.husky/**/*.mjs'],
      env: { browser: false, node: true },
      rules: {
        'eslint/no-console': 'off',
        // Empty environment variables use the same defaults as missing values.
        'typescript/prefer-nullish-coalescing': ['error', { ignorePrimitives: { string: true } }],
      },
    },
  ],
})
