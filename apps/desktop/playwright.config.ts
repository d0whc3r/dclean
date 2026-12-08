import { defineConfig, devices } from '@playwright/test'

/** The E2E suite: each test starts its own `dclean web` on a temporary HOME (`e2e/fixture.ts`). */
export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  reporter: process.env.CI ? 'github' : 'list',
  use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } },
})
