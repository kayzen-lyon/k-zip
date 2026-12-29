// Le moteur tourne dans un fil à part : la page reste fluide pendant le calcul.
import init, { ArchiveBuilder, OpenArchive, digest, formats } from '../pkg/kzip_wasm.js'
import { EngineError, type OutputFile } from './types.ts'

export interface Calls {
  formats(): string
  open(id: number, name: string, data: Uint8Array): void
  close(id: number): void
  inspect(id: number, password: string | null): string
  scan(id: number, password: string | null): string
  test(id: number, password: string | null): string
  read(id: number, index: number, password: string | null): Uint8Array
  extract(id: number, indices: number[], password: string | null): { files: OutputFile[]; failures: string }
  convert(id: number, options: string, password: string | null): Uint8Array
  create(options: string, files: OutputFile[]): Uint8Array
  digest(data: Uint8Array, algorithm: string): string
}

const archives = new Map<number, OpenArchive>()

function get(id: number): OpenArchive {
  const archive = archives.get(id)
  if (!archive) throw new EngineError('invalid', 'archive fermée')
  return archive
}

const calls: Calls = {
  formats,
  open: (id, name, data) => void archives.set(id, new OpenArchive(name, data)),
  close(id) {
    archives.get(id)?.free()
    archives.delete(id)
  },
  inspect: (id, password) => get(id).inspect(password),
  scan: (id, password) => get(id).scan(password),
  test: (id, password) => get(id).test(password),
  read: (id, index, password) => get(id).read(index, password),
  extract(id, indices, password) {
    const files: OutputFile[] = []
    const failures = get(id).extractEach(
      Uint32Array.from(indices),
      password,
      (path: string, data: Uint8Array<ArrayBuffer>, modified: number | null) => {
        files.push({ path, data, modified })
      },
    )
    return { files, failures }
  },
  convert: (id, options, password) => get(id).convert(options, password),
  create(options, files) {
    const builder = new ArchiveBuilder(options)
    for (const file of files) builder.add(file.path, file.data, file.modified)
    return builder.finish()
  },
  digest,
}

const ready = init()

/** Rend les gros tableaux sans les copier. */
function transferable(value: unknown): Transferable[] {
  if (value instanceof Uint8Array) return [value.buffer as ArrayBuffer]
  if (typeof value === 'object' && value !== null && 'files' in value) {
    return (value.files as OutputFile[]).map((f) => f.data.buffer)
  }
  return []
}

self.onmessage = async (event: MessageEvent<{ id: number; name: keyof Calls; args: unknown[] }>) => {
  const { id, name, args } = event.data
  try {
    await ready
    const run = calls[name] as (...args: unknown[]) => unknown
    const value = run(...args)
    self.postMessage({ id, value }, { transfer: transferable(value) })
  } catch (cause) {
    // Un arrêt brutal laisse la mémoire du moteur incohérente : la page repart d'un fil neuf.
    if (cause instanceof WebAssembly.RuntimeError) return reportError(cause)
    const error = EngineError.from(cause)
    self.postMessage({ id, error: { code: error.code, message: error.message } })
  }
}
