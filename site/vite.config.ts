import { readdirSync } from 'node:fs'
import { resolve } from 'node:path'
import { defineConfig } from 'vite'
import { fontPreloads, gabarit } from './outils/gabarit.ts'

const pages = readdirSync(import.meta.dirname).filter((name) => name.endsWith('.html'))

export default defineConfig({
  plugins: [gabarit(), fontPreloads()],
  server: { port: 5318, strictPort: true, fs: { allow: ['..'] } },
  worker: { format: 'es' },
  build: {
    assetsInlineLimit: 0,
    rollupOptions: { input: Object.fromEntries(pages.map((name) => [name.replace('.html', ''), resolve(import.meta.dirname, name)])) },
  },
})
