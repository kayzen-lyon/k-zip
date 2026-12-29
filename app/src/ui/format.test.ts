import { describe, expect, it } from 'vitest'
import type { Entry } from '../engine/backend.ts'
import { rowsIn, search, size, weights } from './format.ts'

const entry = (index: number, path: string, bytes = 10, kind: Entry['kind'] = 'file'): Entry => ({
  index, path, kind, size: bytes, compressedSize: 5, encrypted: false, modified: null, mode: null, linkTarget: null, method: null, crc32: null,
})
const entries = [entry(0, 'a/'  , 0, 'directory'), entry(1, 'a/10.txt'), entry(2, 'a/9.txt'), entry(3, 'a/b/x.PNG', 80), entry(4, 'lu')]

describe('contenu d’une archive', () => {
  it('regroupe par dossier et trie les nombres', () => {
    expect(rowsIn(entries, '').map((r) => r.name)).toEqual(['a', 'lu'])
    expect(rowsIn(entries, 'a').map((r) => r.name)).toEqual(['b', '9.txt', '10.txt'])
    expect(rowsIn(entries, '')[0]).toMatchObject({ indices: [0, 1, 2, 3], size: 100 })
  })
  it('cherche dans tout le chemin', () => {
    expect(search(entries, 'png').map((r) => r.indices)).toEqual([[3]])
  })
  it('range les types par poids', () => {
    expect(weights(entries).map((w) => w.extension)).toEqual(['png', 'txt', '?'])
    expect(weights(entries, 1).map((w) => w.extension)).toEqual(['png', '…'])
  })
  it('écrit les tailles dans la langue choisie', () => {
    expect([size(0, 'fr'), size(1536, 'fr'), size(1536, 'en'), size(null, 'fr')]).toEqual(['0 o', '1,5 Ko', '1.5 KB', '—'])
  })
})
