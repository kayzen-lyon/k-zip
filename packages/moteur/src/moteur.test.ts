import { readFileSync } from 'node:fs'
import { beforeAll, describe, expect, it } from 'vitest'
import { ArchiveBuilder, OpenArchive, digest, formats, initSync } from '../pkg/kzip_wasm.js'
import { EngineError, type Inspection } from './types.ts'

const encode = (text: string) => new TextEncoder().encode(text)

function build(container: string, codec: string | null, password: string | null = null): Uint8Array {
  const options = { format: { container, codec }, level: 6, password, encryptNames: false, zipMethod: 'deflate' }
  const builder = new ArchiveBuilder(JSON.stringify(options))
  builder.add('dossier/été.txt', encode('bonjour '.repeat(500)), 1_700_000_000)
  builder.add('dossier/deux.txt', encode('deux'), null)
  return builder.finish()
}

beforeAll(() => {
  initSync({ module: readFileSync(new URL('../pkg/kzip_wasm_bg.wasm', import.meta.url)) })
})

describe('moteur WebAssembly', () => {
  const cases: [string, string | null][] = [
    ['zip', null], ['7z', null], ['tar', null], ['tar', 'gz'], ['tar', 'bz2'], ['tar', 'xz'], ['tar', 'zst'], ['tar', 'lz4'], ['tar', 'br'],
  ]
  it.each(cases)('aller-retour %s %s', (container, codec) => {
    const suffix = container === 'tar' ? `tar${codec ? `.${codec}` : ''}` : container
    const archive = new OpenArchive(`a.${suffix}`, build(container, codec))
    const found: string[] = []
    const failures = archive.extractEach(new Uint32Array(), null, (path: string, data: Uint8Array) => {
      found.push(`${path}:${data.length}`)
    })
    expect(JSON.parse(failures)).toEqual([])
    expect(found).toEqual(['dossier/été.txt:4000', 'dossier/deux.txt:4'])
  })

  it('demande le mot de passe, puis le vérifie', () => {
    const archive = new OpenArchive('a.zip', build('zip', null, 'clé'))
    const code = (password: string | null) => {
      try {
        archive.read(0, password)
        return 'ok'
      } catch (cause) {
        return EngineError.from(cause).code
      }
    }
    expect([code(null), code('faux'), code('clé')]).toEqual(['password_required', 'bad_password', 'ok'])
  })

  it('n’annonce jamais « sain » sans antivirus', () => {
    const report = JSON.parse(new OpenArchive('a.zip', build('zip', null)).scan(null))
    expect(report.verdict).toBe('unavailable')
  })

  it('garde la date et reconnaît le format au contenu', () => {
    const archive = new OpenArchive('sans-extension', build('zip', null))
    const found: Inspection = JSON.parse(archive.inspect(null))
    expect(found.summary.label).toBe('ZIP')
    expect(found.entries[0]?.modified).toBe(1_700_000_000)
  })

  it('refuse un chemin qui remonte', () => {
    const builder = new ArchiveBuilder(JSON.stringify({ format: { container: 'zip', codec: null } }))
    expect(() => builder.add('../x', encode('x'), null)).toThrow()
  })

  it('empreintes et formats', () => {
    expect(digest(encode('abc'), 'sha256')).toMatch(/^ba7816bf/)
    expect(JSON.parse(formats()).length).toBeGreaterThan(15)
  })
})
