import { defineConfig } from '@playwright/test'

// Writes the screenshots of the docs. `make screenshots` builds dclean first, then runs this.
export default defineConfig({
  testDir: 'screenshots',
  workers: 1,
  timeout: 120_000,
  reporter: 'list',
  use: {
    browserName: 'chromium',
    colorScheme: 'dark',
    viewport: { width: 1440, height: 900 },
  },
})
