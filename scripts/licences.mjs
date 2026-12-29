// Écrit les notices, l'audit, la nomenclature (SBOM) et le tableau des formats
// à partir des dépendances réellement verrouillées. Usage : node scripts/licences.mjs [kzip]
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'

const ROOT = resolve(import.meta.dirname, '..')
const { version } = JSON.parse(readFileSync(resolve(ROOT, 'package.json'), 'utf8'))
const output = (cmd, args, shell = false) => execFileSync(cmd, args, { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 28, shell })
const write = (file, text) => writeFileSync(resolve(ROOT, file), text)
const byName = (a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version)

const meta = JSON.parse(output('cargo', ['metadata', '--format-version', '1', '--locked']))
const ours = new Set(meta.workspace_members)
/** Seules comptent les bibliothèques livrées : ni celles des essais, ni celles de la compilation. */
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]))
const shipped = new Set()
const visit = (id) => {
  if (shipped.has(id)) return
  shipped.add(id)
  nodes.get(id).deps.filter((d) => d.dep_kinds.some((k) => k.kind === null)).forEach((d) => visit(d.pkg))
}
ours.forEach(visit)
const crates = meta.packages.filter((p) => shipped.has(p.id) && !ours.has(p.id)).map((p) => ({
  name: p.name, version: p.version, license: (p.license ?? 'voir le dépôt').replace(/\s*\/\s*/g, ' OR '), url: p.repository ?? p.homepage ?? '',
  folder: dirname(p.manifest_path), purl: `pkg:cargo/${p.name}@${p.version}`,
})).sort(byName)
const npm = Object.values(JSON.parse(output('pnpm licenses list --json --prod -r', [], true))).flat()
  .filter((p) => !p.name.startsWith('@kzip/'))
  .flatMap((p) => p.versions.map((v, n) => ({
    name: p.name, version: v, license: p.license, url: p.homepage ?? '', folder: p.paths[n], purl: `pkg:npm/${p.name.replace('@', '%40')}@${v}`,
  }))).sort(byName)
const all = [...crates, ...npm]

// Textes : regroupés quand ils sont identiques, pour rester lisibles.
const texts = new Map()
const missing = []
for (const p of all) {
  const files = readdirSync(p.folder, { withFileTypes: true }).filter((f) => f.isFile() && /^(licen[cs]e|copying|notice|copyright|unlicense)/i.test(f.name))
  if (files.length === 0) missing.push(p)
  for (const f of files) {
    const text = readFileSync(resolve(p.folder, f.name), 'utf8').replace(/\r/g, '').trim()
    const key = createHash('sha256').update(text.replace(/\s+/g, ' ')).digest('hex')
    const group = texts.get(key) ?? { text, names: new Set() }
    group.names.add(`${p.name} ${p.version}`)
    texts.set(key, group)
  }
}
const line = '='.repeat(78)
mkdirSync(resolve(ROOT, 'LICENSES'), { recursive: true })
write('LICENSES/bibliotheques.txt', [
  `Licences des bibliothèques livrées avec K. Zip ${version}.`,
  missing.length ? `\nSans fichier de licence dans leur paquet ; la licence déclarée s'applique :\n${missing.map((p) => `  ${p.name} ${p.version} : ${p.license} (${p.url})`).join('\n')}` : '',
  ...[...texts.values()].sort((a, b) => b.names.size - a.names.size).map((g) => `${line}\n${[...g.names].join(', ')}\n${line}\n\n${g.text}\n`),
].join('\n') + '\n')

const table = (list) => ['| Bibliothèque | Version | Licence |', '|---|---|---|', ...list.map((p) => `| ${/^https?:/.test(p.url) ? `[${p.name}](${p.url})` : p.name} | ${p.version} | ${p.license} |`)].join('\n')
write('THIRD_PARTY_NOTICES.md', `# Bibliothèques tierces

K. Zip ${version} est sous licence MIT et utilise les bibliothèques ci-dessous, chacune sous sa propre licence. Textes complets : [LICENSES/bibliotheques.txt](LICENSES/bibliotheques.txt), aussi accessibles depuis « À propos ». Fichier produit par \`scripts/licences.mjs\`.

## Rust (${crates.length})

${table(crates)}

## Interface et site (${npm.length})

${table(npm)}
`)

const count = new Map()
all.forEach((p) => count.set(p.license, (count.get(p.license) ?? 0) + 1))
const direct = new Set(meta.packages.filter((p) => ours.has(p.id)).flatMap((p) => p.dependencies.filter((d) => d.kind === null).map((d) => d.name)))
const copyleft = all.filter((p) => /GPL|MPL|EUPL|CDDL/.test(p.license) && !/ OR (MIT|Apache)|^(MIT|Apache-2.0) OR/.test(p.license))
write('DEPENDENCY_AUDIT.md', `# Audit des dépendances

K. Zip ${version}. Produit par \`scripts/licences.mjs\` ; les licences sont bloquées par \`cargo deny check\`.

- ${crates.length} bibliothèques Rust livrées, dont ${crates.filter((p) => direct.has(p.name)).length} choisies directement ; ${npm.length} paquets npm livrés.
- Licences à réciprocité : ${copyleft.length ? copyleft.map((p) => `${p.name} (${p.license})`).join(', ') + '. Utilisées sans modification.' : 'aucune.'}
- Aucune licence GPL, LGPL ou UnRAR imposée.

## Choix directs

${table(crates.filter((p) => direct.has(p.name)))}

## Répartition

| Licence déclarée | Nombre |
|---|---|
${[...count].sort((a, b) => b[1] - a[1]).map(([l, n]) => `| ${l} | ${n} |`).join('\n')}

Projets écartés et raisons : [docs/LICENSING.md](docs/LICENSING.md).
`)

const id = (p) => `SPDXRef-${createHash('sha256').update(p.purl).digest('hex').slice(0, 16)}`
const epoch = process.env.SOURCE_DATE_EPOCH ?? output('git', ['log', '-1', '--format=%ct']).trim()
write('SBOM.spdx.json', `${JSON.stringify({
  spdxVersion: 'SPDX-2.3', dataLicense: 'CC0-1.0', SPDXID: 'SPDXRef-DOCUMENT', name: `kzip-${version}`,
  documentNamespace: `https://zip.kayzen-lyon.com/sbom/${version}`,
  creationInfo: { created: new Date(Number(epoch) * 1000).toISOString().replace('.000', ''), creators: ['Organization: KAYZEN', 'Tool: scripts/licences.mjs'] },
  packages: [
    { SPDXID: 'SPDXRef-kzip', name: 'K. Zip', versionInfo: version, downloadLocation: 'https://github.com/kayzen-lyon/k-zip', filesAnalyzed: false, licenseConcluded: 'MIT', licenseDeclared: 'MIT', copyrightText: 'KAYZEN' },
    ...all.map((p) => ({
      SPDXID: id(p), name: p.name, versionInfo: p.version, downloadLocation: 'NOASSERTION', filesAnalyzed: false, licenseConcluded: 'NOASSERTION',
      licenseDeclared: p.license === 'voir le dépôt' ? 'NOASSERTION' : p.license, copyrightText: 'NOASSERTION',
      externalRefs: [{ referenceCategory: 'PACKAGE-MANAGER', referenceType: 'purl', referenceLocator: p.purl }],
    })),
  ],
  relationships: [
    { spdxElementId: 'SPDXRef-DOCUMENT', relationshipType: 'DESCRIBES', relatedSpdxElement: 'SPDXRef-kzip' },
    ...all.map((p) => ({ spdxElementId: 'SPDXRef-kzip', relationshipType: 'DEPENDS_ON', relatedSpdxElement: id(p) })),
  ],
}, null, 1)}\n`)

const kzip = process.argv[2]
if (kzip) {
  const formats = JSON.parse(output(kzip, ['formats', '--json']))
  const yes = (v) => (v ? 'oui' : '')
  write('docs/FORMATS.md', `# Formats

Produit par \`kzip formats --json\` : ce tableau est celui que le moteur applique.

| Format | Extensions | Lire | Créer | Modifier | Chiffrer | Déchiffrer | Remarque |
|---|---|---|---|---|---|---|---|
${formats.map((f) => `| ${f.label ?? f.name} | ${(f.extensions ?? []).map((e) => `\`${e}\``).join(' ')} | ${yes(f.read)} | ${yes(f.create)} | ${yes(f.edit)} | ${yes(f.encrypt)} | ${yes(f.decrypt)} | ${f.note ?? ''} |`).join('\n')}

Dans le navigateur et sur téléphone : 1 Gio par archive, un seul niveau pour Zstandard, pas de création de ZIP en Zstandard.
`)
}
process.stdout.write(`${crates.length} bibliothèques Rust, ${npm.length} paquets npm, ${texts.size} textes, ${missing.length} sans texte\n`)
