import type { Calls } from './worker.ts'
import {
  type Capability, EngineError, type Failure, type Inspection, type OutputFile, type ScanReport,
  type TestReport, type WriteOptions,
} from './types.ts'

export * from './types.ts'

type Waiting = { resolve: (value: never) => void; reject: (error: EngineError) => void }

/** Au-delà, un onglet risque de manquer de mémoire : on le dit avant d'essayer. */
export const MAX_BYTES = 1024 * 1024 * 1024

export function checkSize(bytes: number): void {
  if (bytes > MAX_BYTES) {
    throw new EngineError('limit', 'Plus de 1 Go : utilisez K. Zip pour ordinateur, sans limite de taille.')
  }
}

/** Le moteur K. Zip dans une page. Aucun fichier ne quitte l'appareil. */
export class Engine {
  #worker: Worker | null = null
  #waiting = new Map<number, Waiting>()
  #next = 1

  #start(): Worker {
    const worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module', name: 'kzip' })
    worker.onmessage = (event: MessageEvent<{ id: number; value: never; error?: { code: string; message: string } }>) => {
      const { id, value, error } = event.data
      const waiting = this.#waiting.get(id)
      this.#waiting.delete(id)
      if (error) waiting?.reject(new EngineError(error.code, error.message))
      else waiting?.resolve(value)
    }
    // Mémoire épuisée ou module absent : le fil est perdu, on repartira d'un neuf.
    worker.onerror = () => this.stop('internal', 'Le moteur s’est arrêté : mémoire insuffisante ou page incomplète.')
    return worker
  }

  #call<K extends keyof Calls>(name: K, args: Parameters<Calls[K]>, transfer: Transferable[] = []): Promise<ReturnType<Calls[K]>> {
    this.#worker ??= this.#start()
    const id = this.#next++
    return new Promise((resolve, reject) => {
      this.#waiting.set(id, { resolve, reject })
      this.#worker?.postMessage({ id, name, args }, transfer)
    })
  }

  /** Arrêt immédiat. Les archives ouvertes sont à rouvrir. */
  stop(code = 'cancelled', message = 'opération annulée'): void {
    this.#worker?.terminate()
    this.#worker = null
    const waiting = [...this.#waiting.values()]
    this.#waiting.clear()
    waiting.forEach((w) => w.reject(new EngineError(code, message)))
  }

  async formats(): Promise<Capability[]> {
    return JSON.parse(await this.#call('formats', []))
  }

  async open(name: string, blob: Blob): Promise<OpenedArchive> {
    checkSize(blob.size)
    const id = this.#next++
    const data = new Uint8Array(await blob.arrayBuffer())
    await this.#call('open', [id, name, data], [data.buffer])
    const secret = (p?: string | null) => p ?? null
    return {
      inspect: async (p) => JSON.parse(await this.#call('inspect', [id, secret(p)])),
      scan: async (p) => JSON.parse(await this.#call('scan', [id, secret(p)])),
      test: async (p) => JSON.parse(await this.#call('test', [id, secret(p)])),
      read: (index, p) => this.#call('read', [id, index, secret(p)]) as Promise<Uint8Array<ArrayBuffer>>,
      extract: async (indices, p) => {
        const { files, failures } = await this.#call('extract', [id, indices, secret(p)])
        return { files, failures: JSON.parse(failures) }
      },
      convert: (options, p) =>
        this.#call('convert', [id, JSON.stringify(options), secret(p)]) as Promise<Uint8Array<ArrayBuffer>>,
      close: () => this.#call('close', [id]),
    }
  }

  create(options: WriteOptions, files: OutputFile[]): Promise<Uint8Array<ArrayBuffer>> {
    checkSize(files.reduce((total, f) => total + f.data.length, 0))
    return this.#call('create', [JSON.stringify(options), files], files.map((f) => f.data.buffer)) as Promise<Uint8Array<ArrayBuffer>>
  }

  async digest(blob: Blob, algorithm: 'sha256' | 'sha512' | 'blake3'): Promise<string> {
    checkSize(blob.size)
    const data = new Uint8Array(await blob.arrayBuffer())
    return this.#call('digest', [data, algorithm], [data.buffer])
  }
}

export interface OpenedArchive {
  inspect(password?: string | null): Promise<Inspection>
  scan(password?: string | null): Promise<ScanReport>
  test(password?: string | null): Promise<TestReport>
  read(index: number, password?: string | null): Promise<Uint8Array<ArrayBuffer>>
  /** `indices` vide : tout. Les chemins rendus sont déjà nettoyés. */
  extract(indices: number[], password?: string | null): Promise<{ files: OutputFile[]; failures: Failure[] }>
  convert(options: WriteOptions, password?: string | null): Promise<Uint8Array<ArrayBuffer>>
  close(): Promise<void>
}
