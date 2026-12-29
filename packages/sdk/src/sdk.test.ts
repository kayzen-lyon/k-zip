// Le client face au vrai service, compilé. Sans l'exécutable, ces essais sont ignorés et le disent.
import { type ChildProcess, spawn } from 'node:child_process'
import { existsSync, mkdtempSync, copyFileSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { KZip } from './index.ts'

const TOKEN = 'jeton-des-essais-0123456789'
const exe = process.env.KZIP_EXE ?? ''
const archives = resolve(import.meta.dirname, '../../../app/e2e/archives')

describe.skipIf(!existsSync(exe))('service local', () => {
  const root = mkdtempSync(join(tmpdir(), 'kzip-sdk-'))
  let service: ChildProcess
  let kzip: KZip

  beforeAll(async () => {
    copyFileSync(join(archives, 'chantier.zip'), join(root, 'chantier.zip'))
    service = spawn(exe, ['serve', '--port', '0', '--root', root], { env: { ...process.env, KZIP_TOKEN: TOKEN } })
    const url = await new Promise<string>((done, fail) => {
      const read = (chunk: Buffer) => {
        const found = /http:\/\/127\.0\.0\.1:\d+/.exec(chunk.toString())
        if (found) done(found[0])
      }
      service.stdout?.on('data', read)
      service.stderr?.on('data', read)
      service.on('exit', () => fail(new Error('le service s’est arrêté')))
    })
    kzip = new KZip({ token: TOKEN, url })
  })
  afterAll(() => {
    service.kill()
    rmSync(root, { recursive: true, force: true })
  })

  const bytes = (name: string) => new Uint8Array(readFileSync(join(archives, name)))

  it('liste les formats et inspecte', async () => {
    expect((await kzip.formats()).some((f) => f.id === 'zip')).toBe(true)
    expect((await kzip.inspect(bytes('chantier.zip'), { name: 'chantier.zip' })).summary.files).toBe(5)
  })
  it('signale une archive piégée', async () => {
    const report = await kzip.scan(bytes('facture-urgente.zip'))
    expect(report.findings.map((f) => f.code)).toContain('path_traversal')
  })
  it('extrait sous la racine, et refuse d’en sortir', async () => {
    expect((await kzip.extract({ archive: 'chantier.zip', destination: 'sortie' })).files).toBe(5)
    await expect(kzip.extract({ archive: 'chantier.zip', destination: '../ailleurs' })).rejects.toMatchObject({ code: 'unsafe_path', status: 400 })
  })
  it('refuse un mauvais jeton', async () => {
    await expect(new KZip({ token: 'faux', url: 'http://127.0.0.1:1' }).formats()).rejects.toThrow()
  })
})
