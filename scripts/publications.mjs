// Relie les fichiers publiés au site : noms, tailles et empreintes, puis SHA256SUMS.
// Usage : node scripts/publications.mjs <dossier des fichiers>
import { createHash } from 'node:crypto'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'

const ROOT = resolve(import.meta.dirname, '..')
const KEYS = [
  ['cli-windows', /^kzip-cli-.*windows/], ['cli-linux', /^kzip-cli-.*linux/], ['cli-macos', /^kzip-cli-.*macos/],
  ['windows', /^KZip-.*windows/], ['macos-arm', /^KZip-.*macos-arm64/], ['macos-intel', /^KZip-.*macos-x64/],
  ['linux-appimage', /\.AppImage$/], ['linux-deb', /\.deb$/], ['linux-rpm', /\.rpm$/], ['android', /\.apk$/],
]
const folder = process.argv[2]
if (!folder) throw new Error('indiquez le dossier des fichiers publiés')
const files = readdirSync(folder).filter((n) => /^k(zip-cli|zip)-/i.test(n)).sort()
const described = files.map((nom) => {
  const data = readFileSync(resolve(folder, nom))
  return { nom, octets: data.length, sha256: createHash('sha256').update(data).digest('hex') }
})
writeFileSync(resolve(folder, 'SHA256SUMS'), described.map((f) => `${f.sha256}  ${f.nom}\n`).join(''))
const target = resolve(ROOT, 'site/publications.json')
const fichiers = Object.fromEntries(KEYS.flatMap(([key, rule]) => {
  const found = described.find((f) => rule.test(f.nom))
  return found ? [[key, found]] : []
}))
writeFileSync(target, `${JSON.stringify({ ...JSON.parse(readFileSync(target, 'utf8')), fichiers }, null, 2)}\n`)
process.stdout.write(`${files.length} fichiers, ${Object.keys(fichiers).length} plateformes reliées\n`)
