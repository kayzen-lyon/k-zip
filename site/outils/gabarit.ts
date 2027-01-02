// Une page = un fichier HTML qui commence par <!--page {…}--> et ne contient que son contenu.
// Ce module Vite l'habille : en-tête du document, bandeau, menu, pied de page, téléchargements.
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import type { Plugin } from 'vite'

const ROOT = resolve(import.meta.dirname, '..')
const SITE = 'https://zip.kayzen-lyon.com'
const REPO = 'https://github.com/kayzen-lyon/k-zip'

interface Page { title: string; description: string; path: string; noindex?: boolean }
/** `etiquette` : publication GitHub propre à ce fichier, quand il sort à part (Android). */
interface Published { nom: string; octets: number; sha256: string; etiquette?: string }
interface Releases { version: string; date: string; certificatAndroid: string; fichiers: Record<string, Published> }

const escape = (text: string) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;')
const partial = (name: string) => readFileSync(resolve(ROOT, 'partials', `${name}.html`), 'utf8').trimEnd()
const releases = (): Releases => JSON.parse(readFileSync(resolve(ROOT, 'publications.json'), 'utf8'))

const readPage = (html: string, file: string): { page: Page; content: string } => {
  const found = /^\s*<!--page\s+([\s\S]*?)-->/.exec(html)
  if (!found) throw new Error(`[gabarit] ${file} : en-tête <!--page {…}--> manquant`)
  const page = JSON.parse(found[1] ?? '') as Page
  if (page.title.length > 60) throw new Error(`[gabarit] ${file} : titre de ${page.title.length} caractères (60 au plus)`)
  if (page.description.length > 155) throw new Error(`[gabarit] ${file} : description de ${page.description.length} caractères (155 au plus)`)
  return { page, content: html.slice(found[0].length) }
}

const mega = (bytes: number) => `${(bytes / 1_048_576).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} Mo`

/** `<!--fichier windows | Télécharger pour Windows-->` : bouton si le fichier est publié, statut honnête sinon. */
function download(key: string, label: string): string {
  const { version, fichiers } = releases()
  const file = fichiers[key]
  if (!file) return '<p class="note"><span class="status soon">En préparation</span> Ce fichier n’est pas encore publié. En attendant, <a href="/app/">l’application web</a> fonctionne sur cet appareil.</p>'
  return `<div class="download-row"><a class="btn btn-navy" href="${REPO}/releases/download/${file.etiquette ?? `v${version}`}/${file.nom}"><svg width="18" height="18" aria-hidden="true"><use href="#i-download" /></svg>${escape(label)} <small>(${mega(file.octets)})</small></a></div>
<p class="hash-line">SHA-256 <code class="hash">${file.sha256}</code></p>`
}

/** `{{lien:windows}}` et `{{taille:windows}}` : fichier publié. La construction échoue s'il manque. */
function published(kind: string, key: string): string {
  const { version, fichiers } = releases()
  const file = fichiers[key]
  if (!file) throw new Error(`[gabarit] fichier non publié : ${key}`)
  return kind === 'lien' ? `${REPO}/releases/download/${file.etiquette ?? `v${version}`}/${file.nom}` : mega(file.octets)
}

/** Les exemples affichés sont des fichiers compilés avec le projet : ils ne peuvent pas se périmer. */
const EXAMPLES: Record<string, string> = { rust: 'crates/kzip-core/examples/extraire.rs', typescript: 'packages/sdk/exemple.ts' }
function example(key: string): string {
  const file = EXAMPLES[key]
  if (!file) throw new Error(`[gabarit] exemple inconnu : ${key}`)
  return `<pre class="code-bloc"><code>${escape(readFileSync(resolve(ROOT, '..', file), 'utf8').trimEnd())}</code></pre>`
}

function fill(html: string): string {
  const { version, date, certificatAndroid, fichiers } = releases()
  const values: Record<string, string> = {
    version, certificatAndroid, depot: REPO, date,
    dateLongue: new Date(`${date}T12:00:00Z`).toLocaleDateString('fr-FR', { day: 'numeric', month: 'long', year: 'numeric' }),
  }
  return html
    .replace(/<!--fichier\s+([\w-]+)\s*\|\s*(.+?)-->/g, (_m, key: string, label: string) => download(key, label))
    .replace(/<!--exemple\s+([\w-]+)-->/g, (_m, key: string) => example(key))
    .replace(/<!--statut\s+([\w-]+)-->/g, (_m, key: string) =>
      fichiers[key] ? '<span class="status ok">Disponible</span>' : '<span class="status soon">En préparation</span>')
    .replace(/\{\{(lien|taille):([\w-]+)\}\}/g, (_m, kind: string, key: string) => published(kind, key))
    .replace(/\{\{(\w+)\}\}/g, (_m, key: string) => {
      const value = values[key]
      if (value === undefined) throw new Error(`[gabarit] variable inconnue : ${key}`)
      return escape(value)
    })
}

/** Espaces insécables de la typographie française, dans le texte seulement : ni balises, ni code. */
function typeset(html: string): string {
  return html.split(/(<pre[\s\S]*?<\/pre>|<code[\s\S]*?<\/code>|<[^>]+>)/).map((part) => part.startsWith('<') ? part
    : part.replaceAll('K. Zip', 'K.&nbsp;Zip').replace(/ ([:;?!»%€])/g, '&nbsp;$1').replace(/« /g, '«&nbsp;')).join('')
}

export function dress(html: string, file: string): string {
  const { page, content } = readPage(html, file)
  const url = `${SITE}${page.path}`
  const title = escape(page.title)
  const description = escape(page.description)
  const publisher = {
    '@type': 'Organization', '@id': 'https://www.kayzen-lyon.com/#organization', name: 'KAYZEN', url: 'https://www.kayzen-lyon.com/',
    email: 'contact@kayzen-lyon.fr', telephone: '+33487776861',
    address: { '@type': 'PostalAddress', streetAddress: '6 rue Pierre Termier', postalCode: '69009', addressLocality: 'Lyon', addressCountry: 'FR' },
  }
  const graph: object[] = [publisher, { '@type': 'WebPage', '@id': `${url}#page`, url, name: page.title, description: page.description, inLanguage: 'fr-FR', publisher: { '@id': publisher['@id'] } }]
  if (page.path === '/') {
    graph.push({
      '@type': 'SoftwareApplication', '@id': `${SITE}/#logiciel`, name: 'K. Zip', alternateName: 'K. Zip by KAYZEN', url: SITE, softwareVersion: releases().version,
      applicationCategory: 'UtilitiesApplication', operatingSystem: 'Windows, macOS, Linux, Android, navigateur web', license: 'https://opensource.org/license/mit',
      offers: { '@type': 'Offer', price: 0, priceCurrency: 'EUR' }, publisher: { '@id': publisher['@id'] }, image: `${SITE}/icon-512.png`,
      downloadUrl: `${SITE}/telecharger`, screenshot: `${SITE}/captures/securite-1280.webp`,
    })
  } else {
    graph.push({ '@type': 'BreadcrumbList', itemListElement: [
      { '@type': 'ListItem', position: 1, name: 'Accueil', item: `${SITE}/` },
      { '@type': 'ListItem', position: 2, name: page.title.split(' : ')[0], item: url },
    ] })
  }
  // La FAQ structurée est lue dans la page : les deux ne peuvent pas diverger.
  const questions = [...content.matchAll(/<details><summary>([\s\S]*?)<\/summary>\s*<p>([\s\S]*?)<\/p>/g)]
    .map(([, q = '', a = '']) => ({ '@type': 'Question', name: q.trim(), acceptedAnswer: { '@type': 'Answer', text: a.replace(/<[^>]+>/g, '').trim() } }))
  if (questions.length > 0) graph.push({ '@type': 'FAQPage', '@id': `${url}#faq`, mainEntity: questions })

  const body = [partial('sprite'), partial('topbar'), partial('header'), content, partial('footer'), partial('a11y')].join('\n')
  return `<!doctype html>
<html lang="fr">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <script src="/theme-init.js"></script>
    <title>${title}</title>
    <meta name="description" content="${description}" />
    ${page.noindex ? '<meta name="robots" content="noindex" />' : `<link rel="canonical" href="${url}" />`}
    <meta name="color-scheme" content="light dark" />
    <meta name="theme-color" content="#132944" />
    <link rel="icon" href="/favicon.svg" type="image/svg+xml" />
    <link rel="apple-touch-icon" href="/apple-touch-icon.png" />
    <meta property="og:type" content="website" />
    <meta property="og:site_name" content="K. Zip" />
    <meta property="og:locale" content="fr_FR" />
    <meta property="og:title" content="${title}" />
    <meta property="og:description" content="${description}" />
    <meta property="og:url" content="${url}" />
    <meta property="og:image" content="${SITE}/partage.png" />
    <meta property="og:image:width" content="1200" />
    <meta property="og:image:height" content="630" />
    <meta property="og:image:alt" content="K. Zip by KAYZEN : ouvrez vos ZIP, 7z et RAR, gratuitement" />
    <meta name="twitter:card" content="summary_large_image" />
    <script type="application/ld+json">${JSON.stringify({ '@context': 'https://schema.org', '@graph': graph }).replace(/</g, '\\u003c')}</script>
  </head>
  <body>
${typeset(fill(body))}
    <script type="module" src="/src/main.ts"></script>
  </body>
</html>
`
}

export const gabarit = (): Plugin => ({
  name: 'kzip-gabarit',
  transformIndexHtml: { order: 'pre', handler: (html, ctx) => dress(html, ctx.filename) },
  configureServer(server) {
    server.watcher.add([resolve(ROOT, 'partials'), resolve(ROOT, 'publications.json')])
    server.watcher.on('change', (file) => { if (/partials|publications/.test(file)) server.ws.send({ type: 'full-reload' }) })
  },
})

/** Précharge les deux polices latines : le texte s'affiche d'emblée dans sa police finale. */
export const fontPreloads = (): Plugin => ({
  name: 'kzip-polices',
  apply: 'build',
  transformIndexHtml: {
    order: 'post',
    handler: (_html, ctx) => Object.keys(ctx.bundle ?? {})
      .filter((name) => /(outfit|plus-jakarta-sans)-latin-wght-normal-[\w-]+\.woff2$/.test(name))
      .map((file) => ({ tag: 'link', attrs: { rel: 'preload', href: `/${file}`, as: 'font', type: 'font/woff2', crossorigin: '' }, injectTo: 'head' as const })),
  },
})
