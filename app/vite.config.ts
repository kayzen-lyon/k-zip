import { readFileSync } from 'node:fs'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vitest/config'
import { VitePWA } from 'vite-plugin-pwa'

const { version } = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8')) as { version: string }
const OUT: Record<string, string> = { bureau: 'dist-bureau', mobile: 'dist-mobile' }
const ARCHIVES = ['.zip', '.7z', '.rar', '.tar', '.gz', '.tgz', '.bz2', '.xz', '.zst', '.iso', '.cab']

// Trois sorties, une seule interface : page web installable, bureau (Tauri), mobile (Capacitor).
export default defineConfig(({ mode, command, isPreview }) => {
  const web = mode === 'web' || (command === 'serve' && mode === 'development')
  return {
    base: command === 'serve' && !isPreview ? '/' : web ? '/app/' : './',
    define: { __APP_VERSION__: JSON.stringify(version) },
    test: { include: ['src/**/*.test.ts'] },
    server: { port: 5317, strictPort: true },
    build: { outDir: OUT[mode] ?? 'dist-web', emptyOutDir: true, assetsInlineLimit: 0 },
    worker: { format: 'es' as const },
    plugins: [
      react(),
      web && command === 'build' && VitePWA({
        injectRegister: false,
        registerType: 'autoUpdate',
        filename: 'sw.js',
        workbox: { globPatterns: ['**/*.{js,css,html,svg,png,woff2,wasm}'], maximumFileSizeToCacheInBytes: 8 * 1024 * 1024 },
        manifest: {
          name: 'K. Zip', short_name: 'K. Zip', lang: 'fr', start_url: '/app/', scope: '/app/', display: 'standalone',
          description: 'Compresser, extraire et analyser vos archives, sans rien envoyer.',
          background_color: '#ffffff', theme_color: '#132944', categories: ['utilities', 'productivity'],
          icons: [
            { src: 'icon-192.png', sizes: '192x192', type: 'image/png' },
            { src: 'icon-512.png', sizes: '512x512', type: 'image/png' },
            { src: 'icon-maskable-512.png', sizes: '512x512', type: 'image/png', purpose: 'maskable' },
          ],
          file_handlers: [{ action: '/app/', accept: { 'application/zip': ARCHIVES } }],
        },
      }),
    ],
  }
})
