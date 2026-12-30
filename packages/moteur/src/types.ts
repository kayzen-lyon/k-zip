// Miroir des types sérialisés par le moteur Rust (crates/kzip-core et kzip-security).

export type EntryKind = 'file' | 'directory' | 'symlink' | 'hardlink' | 'special'

export interface Entry {
  index: number
  path: string
  kind: EntryKind
  size: number | null
  compressedSize: number | null
  encrypted: boolean
  modified: number | null
  mode: number | null
  linkTarget: string | null
  method: string | null
  crc32: number | null
}

export type Severity = 'info' | 'warning' | 'danger'

export interface Finding {
  code: string
  severity: Severity
  path: string | null
  detail: string | null
}

export interface Format {
  container: string
  codec: string | null
}

export interface Summary {
  format: Format
  label: string
  files: number
  directories: number
  archiveBytes: number
  declaredBytes: number | null
  encrypted: boolean
}

export interface Inspection {
  summary: Summary
  entries: Entry[]
  findings: Finding[]
}

export type Verdict = 'clean' | 'suspicious' | 'malicious' | 'encrypted' | 'unavailable' | 'error'

export interface ScanReport {
  verdict: Verdict
  label: string
  summary: Summary | null
  findings: Finding[]
  scanners: { id: string; name: string }[]
  scanned: number
  notScanned: number
  /** Constats absents de la liste, trop longue. Le verdict en tient compte. */
  omittedFindings: number
  error: string | null
}

export interface Failure {
  path: string
  code: string
  message: string
}

export interface TestReport {
  files: number
  bytes: number
  failures: Failure[]
}

export interface Capability {
  id: string
  label: string
  extensions: string[]
  read: boolean
  create: boolean
  edit: boolean
  decrypt: boolean
  encrypt: boolean
  volumes: boolean
  note: string | null
}

export type ZipMethod = 'deflate' | 'zstd' | 'bzip2' | 'xz'

export interface WriteOptions {
  format: Format
  level: number
  password: string | null
  encryptNames: boolean
  zipMethod: ZipMethod
}

export interface OutputFile {
  path: string
  data: Uint8Array<ArrayBuffer>
  modified: number | null
}

/** Erreur du moteur. `code` est stable ; `message` est en français. */
export class EngineError extends Error {
  readonly code: string

  constructor(code: string, message: string) {
    super(message)
    this.name = 'EngineError'
    this.code = code
  }

  static from(cause: unknown): EngineError {
    if (cause instanceof EngineError) return cause
    const text = cause instanceof Error ? cause.message : String(cause)
    try {
      const body: unknown = JSON.parse(text)
      if (typeof body === 'object' && body !== null && 'code' in body && 'message' in body) {
        return new EngineError(String(body.code), String(body.message))
      }
    } catch {
      // Ce n'était pas une erreur du moteur : on garde son texte.
    }
    return new EngineError('internal', text)
  }
}
