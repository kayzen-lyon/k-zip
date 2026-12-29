import type { Capability, Failure, Inspection, ScanReport } from '@kzip/moteur/types'

export type { Capability, Entry, Finding, Inspection, ScanReport, Verdict } from '@kzip/moteur/types'

export interface ClientOptions {
  /** Jeton affiché par `kzip serve`. */
  token: string
  /** Par défaut : http://127.0.0.1:7319 */
  url?: string
  fetch?: typeof fetch
}

export interface ReadOptions {
  /** Nom d'origine du fichier : il aide à reconnaître les formats sans signature. */
  name?: string
  password?: string
  signal?: AbortSignal
}

export interface ExtractOptions {
  /** Chemins relatifs au dossier donné à `kzip serve --root`. */
  archive: string
  destination: string
  password?: string
  overwrite?: 'rename' | 'skip' | 'replace' | 'fail'
  layout?: 'smart' | 'flat' | 'subfolder'
}

export interface ExtractReport {
  destination: string
  files: number
  directories: number
  links: number
  bytes: number
  skipped: { path: string; reason: string }[]
  renamed: { from: string; to: string }[]
  failures: Failure[]
  /** Fichiers écrits sans que l'antivirus ait pu les contrôler. */
  notScanned: number
}

export type JobState =
  | { state: 'running' }
  | { state: 'done'; report: ScanReport }
  | { state: 'failed'; error: string }
  | { state: 'cancelled' }

/** Refus ou échec du service. `code` est stable, `message` est en français. */
export class KZipError extends Error {
  readonly code: string
  readonly status: number

  constructor(code: string, message: string, status: number) {
    super(message)
    this.name = 'KZipError'
    this.code = code
    this.status = status
  }
}

const POLL_MS = 150

/** Attend, et rend la main dès l'annulation. */
const pause = (ms: number, signal?: AbortSignal) => new Promise<void>((resolve) => {
  if (signal?.aborted) return resolve()
  const done = () => { clearTimeout(timer); signal?.removeEventListener('abort', done); resolve() }
  const timer = setTimeout(done, ms)
  signal?.addEventListener('abort', done)
})

/** Client du service local de K. Zip (`kzip serve`). Rien ne quitte la machine. */
export class KZip {
  readonly #url: string
  readonly #token: string
  readonly #fetch: typeof fetch

  constructor({ token, url = 'http://127.0.0.1:7319', fetch: custom = fetch }: ClientOptions) {
    this.#url = url.replace(/\/$/, '')
    this.#token = token
    this.#fetch = custom
  }

  async #request<T>(method: string, path: string, init: { body?: BodyInit; headers?: Record<string, string>; signal?: AbortSignal } = {}): Promise<T> {
    const response = await this.#fetch(`${this.#url}/api/v1${path}`, {
      method,
      body: init.body ?? null,
      signal: init.signal ?? null,
      headers: { authorization: `Bearer ${this.#token}`, ...init.headers },
    })
    if (response.status === 204) return undefined as T
    const body = await response.json().catch(() => null) as { error?: { code: string; message: string } } | null
    if (!response.ok) {
      throw new KZipError(body?.error?.code ?? 'http', body?.error?.message ?? `réponse ${response.status}`, response.status)
    }
    return body as T
  }

  #upload<T>(path: string, data: Blob | Uint8Array<ArrayBuffer>, { name, password, signal }: ReadOptions): Promise<T> {
    const query = name ? `?name=${encodeURIComponent(name)}` : ''
    // Un en-tête ne transporte que des octets : le mot de passe y est écrit en UTF-8.
    const secret = password === undefined ? null : String.fromCharCode(...new TextEncoder().encode(password))
    const headers = { 'content-type': 'application/octet-stream', ...(secret !== null && { 'x-kzip-password': secret }) }
    return this.#request<T>('POST', `${path}${query}`, { body: data, headers, ...(signal && { signal }) })
  }

  formats(): Promise<Capability[]> {
    return this.#request('GET', '/archive/formats')
  }

  /** Contenu et constats de structure, sans rien extraire. */
  inspect(data: Blob | Uint8Array<ArrayBuffer>, options: ReadOptions = {}): Promise<Inspection> {
    return this.#upload('/archive/inspect', data, options)
  }

  extract(options: ExtractOptions): Promise<ExtractReport> {
    return this.#request('POST', '/archive/extract', { body: JSON.stringify(options), headers: { 'content-type': 'application/json' } })
  }

  job(id: string): Promise<JobState> {
    return this.#request('GET', `/security/jobs/${encodeURIComponent(id)}`)
  }

  cancel(id: string): Promise<void> {
    return this.#request('DELETE', `/security/jobs/${encodeURIComponent(id)}`)
  }

  /** Analyse complète. Attend le résultat ; `signal` l'annule aussi côté service. */
  async scan(data: Blob | Uint8Array<ArrayBuffer>, options: ReadOptions = {}): Promise<ScanReport> {
    const { id } = await this.#upload<{ id: string }>('/security/scan', data, options)
    for (;;) {
      if (options.signal?.aborted) {
        await this.cancel(id).catch(() => undefined)
        throw new KZipError('cancelled', 'analyse annulée', 0)
      }
      const job = await this.job(id)
      if (job.state === 'done') return job.report
      if (job.state !== 'running') {
        throw new KZipError(job.state, job.state === 'failed' ? job.error : 'analyse annulée', 0)
      }
      await pause(POLL_MS, options.signal)
    }
  }
}
