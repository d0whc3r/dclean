import process from 'node:process'
import { fileURLToPath } from 'node:url'

import tailwindcss from '@tailwindcss/vite'
import { tanstackRouter } from '@tanstack/router-plugin/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

const host = process.env.TAURI_DEV_HOST
/** The URL of a running `dclean web` (without the token), so `pnpm dev` can use its API. */
const apiTarget = process.env.DCLEAN_API

// https://vite.dev/config/
export default defineConfig({
  // The router plugin must come before react().
  plugins: [
    tanstackRouter({ target: 'react', autoCodeSplitting: true }),
    react({ compiler: true }),
    tailwindcss(),
  ],
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url)),
    },
  },
  // The same build runs in Tauri and under `dclean web` at `/`. The CSP loads fonts only from the
  // app, so Vite must not inline them as data: URIs.
  base: '/',
  build: {
    assetsInlineLimit: 0,
    rolldownOptions: {
      output: {
        // React and React DOM are 210 KB of the shell. A chunk of their own keeps the main chunk
        // below 500 KB, and it stays cached when only the app code changes.
        codeSplitting: {
          groups: [
            { name: 'react', test: /[\\/]node_modules[\\/](react|react-dom|scheduler)[\\/]/u },
          ],
        },
      },
    },
  },
  // Vite options for `tauri dev` and `tauri build`: keep the Rust errors visible, and use a fixed port.
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: 'ws', host, port: 1421 } : undefined,
    proxy: apiTarget ? { '/api': { target: apiTarget, changeOrigin: true } } : undefined,
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
})
