import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

import { expect } from '@playwright/test'

import { callMcpTool, test } from './fixture'

/** The text of `path`, or '' until the server writes it. */
function read(path: string) {
  return existsSync(path) ? readFileSync(path, 'utf8') : ''
}

test('the MCP switch writes config.toml, and the MCP tab lists the recent calls', async ({
  page,
  ws,
}) => {
  await page.getByRole('link', { name: /^MCP/u }).click()
  const server = page.getByRole('switch', { name: 'MCP server' })
  await expect(server).not.toBeChecked()

  await server.click()

  const config = join(ws.root, 'config/dclean/config.toml')
  await expect.poll(() => read(config)).toMatch(/\[mcp\]\nenabled = true/u)
  await expect(server).toBeChecked()

  expect(await callMcpTool(ws, 'list_rules')).toContain('"id":2')
  // No reload: the tab reads the calls of the other process again by itself.
  const calls = page.getByRole('table', { name: 'Recent MCP calls' })
  await expect(calls.getByText('list_rules')).toBeVisible()
  await expect(calls.getByText('Succeeded')).toBeVisible()
  // The headline of the tab names the last call too; this is the line of the setup step.
  await expect(page.getByText(/^The last call was list_rules on /u)).toBeVisible()
})
