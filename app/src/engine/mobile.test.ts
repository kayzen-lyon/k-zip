import { beforeEach, describe, expect, it, vi } from 'vitest'

const fs = vi.hoisted(() => ({
  readdir: vi.fn(), writeFile: vi.fn(), appendFile: vi.fn(), deleteFile: vi.fn(), mkdir: vi.fn(), rmdir: vi.fn(),
}))
const share = vi.hoisted(() => vi.fn())
vi.mock('@capacitor/filesystem', () => ({ Directory: { Documents: 'DOCUMENTS' }, Filesystem: fs }))
vi.mock('@capacitor/share', () => ({ Share: { share } }))
vi.mock('@capacitor/app', () => ({ App: {} }))

import { CHUNK, saveFile, saveFolder } from './mobile.ts'

const bytes = (length: number) => new Uint8Array(length).map((_, i) => i % 251)

beforeEach(() => {
  vi.resetAllMocks()
  vi.stubGlobal('FileReader', class {
    result = ''
    onload = () => undefined
    readAsDataURL(blob: Blob) {
      void blob.arrayBuffer().then((b) => { this.result = `data:;base64,${Buffer.from(b).toString('base64')}`; this.onload() })
    }
  })
  fs.readdir.mockResolvedValue({ files: [] })
  fs.writeFile.mockResolvedValue({ uri: 'file:///a' })
  share.mockResolvedValue({})
})

describe('enregistrement sur le téléphone', () => {
  it('écrit un gros fichier par morceaux, sans perdre un octet', async () => {
    const data = bytes(CHUNK * 2 + 5)
    await expect(saveFile('photos.zip', data)).resolves.toBe('Documents/K. Zip/photos.zip')
    const parts = [...fs.writeFile.mock.calls, ...fs.appendFile.mock.calls].map(([o]) => o.data as string)
    expect(parts).toHaveLength(3)
    expect(Buffer.from(parts.join(''), 'base64').equals(Buffer.from(data))).toBe(true)
  })

  it('ne remplace jamais un fichier existant', async () => {
    fs.readdir.mockResolvedValue({ files: [{ name: 'Photos.zip' }] })
    await expect(saveFile('photos.zip', bytes(3))).resolves.toBe('Documents/K. Zip/photos (2).zip')
  })

  it('efface le fichier incomplet quand la place manque', async () => {
    fs.appendFile.mockRejectedValue(new Error('ENOSPC'))
    fs.deleteFile.mockResolvedValue(undefined)
    await expect(saveFile('a.zip', bytes(CHUNK + 1))).rejects.toMatchObject({ code: 'io' })
    expect(fs.deleteFile).toHaveBeenCalledOnce()
    expect(share).not.toHaveBeenCalled()
  })

  it('garde le fichier quand le partage est refermé', async () => {
    share.mockRejectedValue(new Error('Share canceled'))
    await expect(saveFile('a.zip', bytes(3))).resolves.toBe('Documents/K. Zip/a.zip')
  })

  it('efface le dossier incomplet, et seulement le sien', async () => {
    fs.mkdir.mockRejectedValueOnce(new Error('existe')).mockResolvedValue(undefined)
    fs.writeFile.mockRejectedValue(new Error('ENOSPC'))
    fs.rmdir.mockResolvedValue(undefined)
    await expect(saveFolder('a', [{ path: 'x.txt', data: bytes(3) }] as never)).rejects.toMatchObject({ code: 'io' })
    expect(fs.rmdir).toHaveBeenCalledWith(expect.objectContaining({ path: 'K. Zip/a (2)' }))
  })
})
