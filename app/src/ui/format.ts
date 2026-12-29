import type { Entry } from '../engine/backend.ts'

export function size(bytes: number | null, language: string): string {
  if (bytes === null) return '—'
  const units = language === 'fr' ? ['o', 'Ko', 'Mo', 'Go', 'To'] : ['B', 'KB', 'MB', 'GB', 'TB']
  const power = bytes < 1 ? 0 : Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1)
  const value = bytes / 1024 ** power
  const digits = power === 0 || value >= 100 ? 0 : 1
  return `${value.toLocaleString(language, { maximumFractionDigits: digits })} ${units[power]}`
}

export function date(seconds: number | null, language: string): string {
  return seconds === null ? '—' : new Date(seconds * 1000).toLocaleDateString(language, { dateStyle: 'medium' })
}

export interface Row {
  key: string
  name: string
  /** `null` pour un dossier. */
  entry: Entry | null
  indices: number[]
  size: number
  packed: number | null
}

const trim = (path: string) => path.replace(/^\/+|\/+$/g, '')

/** Contenu direct d'un dossier de l'archive, dossiers d'abord. */
export function rowsIn(entries: Entry[], folder: string): Row[] {
  const prefix = folder ? `${folder}/` : ''
  const folders = new Map<string, Row>()
  const files: Row[] = []
  for (const entry of entries) {
    const path = trim(entry.path)
    if (!path.startsWith(prefix) || path === folder) continue
    const rest = path.slice(prefix.length)
    const cut = rest.indexOf('/')
    if (cut === -1 && entry.kind !== 'directory') {
      files.push({ key: `f${entry.index}`, name: rest, entry, indices: [entry.index], size: entry.size ?? 0, packed: entry.compressedSize })
      continue
    }
    const name = cut === -1 ? rest : rest.slice(0, cut)
    const row = folders.get(name) ?? { key: `d${name}`, name, entry: null, indices: [], size: 0, packed: null }
    row.indices.push(entry.index)
    row.size += entry.size ?? 0
    folders.set(name, row)
  }
  const byName = (a: Row, b: Row) => a.name.localeCompare(b.name, undefined, { numeric: true })
  return [...[...folders.values()].sort(byName), ...files.sort(byName)]
}

export function search(entries: Entry[], text: string): Row[] {
  const wanted = text.toLowerCase()
  return entries
    .filter((e) => e.kind !== 'directory' && e.path.toLowerCase().includes(wanted))
    .map((e) => ({ key: `f${e.index}`, name: e.path, entry: e, indices: [e.index], size: e.size ?? 0, packed: e.compressedSize }))
}

export interface Weight {
  extension: string
  bytes: number
  share: number
}

/** Les types de fichiers les plus lourds, le reste regroupé sous « … ». */
export function weights(entries: Entry[], max = 5): Weight[] {
  const totals = new Map<string, number>()
  for (const { path, size: bytes } of entries) {
    if (!bytes) continue
    const extension = /[^/.]\.([A-Za-z0-9]{1,8})$/.exec(path)?.[1]?.toLowerCase() ?? '?'
    totals.set(extension, (totals.get(extension) ?? 0) + bytes)
  }
  const sorted = [...totals].sort((a, b) => b[1] - a[1])
  const total = sorted.reduce((n, [, bytes]) => n + bytes, 0)
  const rest = sorted.slice(max).reduce((n, [, bytes]) => n + bytes, 0)
  const kept = [...sorted.slice(0, max), ...(rest > 0 ? [['…', rest] as [string, number]] : [])]
  return kept.map(([extension, bytes]) => ({ extension, bytes, share: bytes / total }))
}
