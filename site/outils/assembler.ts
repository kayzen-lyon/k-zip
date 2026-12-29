// Après la construction : plan du site, en-têtes de sécurité, et application web sous /app/.
import { cpSync, existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'

const ROOT = resolve(import.meta.dirname, '..')
const DIST = resolve(ROOT, 'dist')
const APP = resolve(ROOT, '../app/dist-web')
if (!existsSync(APP)) throw new Error('app/dist-web manquant : lancez « pnpm --filter @kzip/app build:web » d’abord.')
cpSync(APP, resolve(DIST, 'app'), { recursive: true })

const { date } = JSON.parse(readFileSync(resolve(ROOT, 'publications.json'), 'utf8')) as { date: string }
const urls = readdirSync(ROOT).filter((n) => n.endsWith('.html')).flatMap((name) => {
  const header = /^\s*<!--page\s+([\s\S]*?)-->/.exec(readFileSync(resolve(ROOT, name), 'utf8'))?.[1]
  const page = JSON.parse(header ?? '{}') as { path: string; noindex?: boolean }
  return page.noindex ? [] : [`  <url><loc>https://zip.kayzen-lyon.com${page.path}</loc><lastmod>${date}</lastmod></url>`]
})
writeFileSync(resolve(DIST, 'sitemap.xml'), `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls.sort().join('\n')}\n</urlset>\n`)

const csp = [
  "default-src 'none'", "script-src 'self' 'wasm-unsafe-eval'", "worker-src 'self' blob:", "style-src 'self' 'unsafe-inline'",
  "img-src 'self' data: blob:", "media-src 'self' blob:", "font-src 'self'", "connect-src 'self'", "manifest-src 'self'",
  "base-uri 'none'", "form-action 'none'", "frame-ancestors 'none'",
].join('; ')
writeFileSync(resolve(DIST, '_headers'), `/*
  Content-Security-Policy: ${csp}
  Strict-Transport-Security: max-age=31536000
  X-Content-Type-Options: nosniff
  X-Frame-Options: DENY
  Referrer-Policy: strict-origin-when-cross-origin
  Permissions-Policy: camera=(), microphone=(), geolocation=(), payment=()
  Cross-Origin-Opener-Policy: same-origin

/assets/*
  Cache-Control: public, max-age=31536000, immutable

/app/assets/*
  Cache-Control: public, max-age=31536000, immutable

/app/sw.js
  Cache-Control: no-cache
`)
console.info(`Site assemblé : ${urls.length} pages dans le plan.`)
