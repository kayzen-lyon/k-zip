import { readFile } from 'node:fs/promises'
import { KZip } from '@kzip/sdk'

const kzip = new KZip({ token: process.env.KZIP_TOKEN ?? '' })
const piece = await readFile('piece-jointe.zip')
const { label, findings } = await kzip.scan(new Uint8Array(piece), { name: 'piece-jointe.zip' })

console.log(label)
for (const { code, path } of findings) console.log(code, path)
