import type {
  Capability, Failure, Inspection, ScanReport, TestReport, WriteOptions,
} from '@kzip/moteur/types'

export * from '@kzip/moteur/types'

export interface ArchiveRef {
  id: string
  name: string
  size: number
  /** Emplacement sur le disque ; absent dans un navigateur. */
  path: string | null
}

export interface InputRef {
  id: string
  name: string
  size: number
  directory: boolean
}

export interface Progress {
  phase: 'listing' | 'extracting' | 'compressing' | 'verifying' | 'scanning'
  current: string
  doneBytes: number
  totalBytes: number
  doneFiles: number
}

/** Suivi d'un travail : son identifiant sert aussi à l'annuler. */
export interface Job {
  id: string
  onProgress: (progress: Progress) => void
}

/** Ce qui manque prend la valeur standard du moteur. */
export interface Limits {
  maxTotalBytes?: number
  maxEntryBytes?: number
  maxEntries?: number
  maxRatio?: number
  ratioFloorBytes?: number
  maxMemoryBytes?: number
  maxSeconds?: number
}

export interface ExtractOptions {
  password: string | null
  /** `null` : tout. */
  selection: number[] | null
  destination: string | null
  overwrite: 'rename' | 'skip' | 'replace'
  layout: 'smart' | 'subfolder' | 'flat'
  keepLinks: boolean
  scan: boolean
  limits: Limits
}

export interface ExtractResult {
  destination: string | null
  files: number
  bytes: number
  skipped: { path: string; reason: string; detail: string | null }[]
  renamed: { from: string; to: string }[]
  failures: Failure[]
  notScanned: number
}

export interface CreateOptions {
  name: string
  write: WriteOptions
  exclude: string[]
  volumeBytes: number | null
  verify: boolean
}

export interface Created {
  name: string
  bytes: number
  path: string | null
  /** Éléments que la conversion n'a pas pu reprendre. */
  skipped?: number
}

export interface Launch {
  action: 'open' | 'extract' | 'compress' | 'scan'
  items: InputRef[]
}

export interface DuplicateGroup {
  size: number
  files: string[]
}

/** Où finissent les fichiers extraits. */
export type Delivery = 'disk' | 'folder' | 'download' | 'documents'

/**
 * Tout ce que l'interface sait demander. Deux réalisations : le programme de bureau
 * (moteur natif) et le navigateur ou le mobile (moteur WebAssembly).
 */
export interface Backend {
  kind: 'desktop' | 'web' | 'mobile'
  delivery: Delivery
  formats(): Promise<Capability[]>
  scanners(): Promise<string[]>
  pickArchive(): Promise<ArchiveRef | null>
  pickFiles(): Promise<InputRef[]>
  /** Absent là où le système ne sait pas donner un dossier. */
  pickFolder: (() => Promise<InputRef[]>) | null
  asArchive(input: InputRef): ArchiveRef
  onDrop(handlers: { over: (active: boolean) => void; drop: (items: InputRef[]) => void }): () => void
  onLaunch(handler: (launch: Launch) => void): () => void
  /** Touche Retour du téléphone. `back` rend faux quand il n'y a plus rien à fermer. */
  onBack: ((back: () => boolean) => () => void) | null
  inspect(archive: ArchiveRef, password: string | null, limits: Limits): Promise<Inspection>
  preview(archive: ArchiveRef, index: number, password: string | null): Promise<Uint8Array<ArrayBuffer>>
  scan(job: Job, archive: ArchiveRef, password: string | null, limits: Limits): Promise<ScanReport>
  test(job: Job, archive: ArchiveRef, password: string | null, limits: Limits): Promise<TestReport>
  extract(job: Job, archive: ArchiveRef, options: ExtractOptions): Promise<ExtractResult | null>
  /** `null` : l'utilisateur a fermé la fenêtre « Enregistrer sous ». */
  create(job: Job, inputs: InputRef[], options: CreateOptions): Promise<Created | null>
  convert(job: Job, archive: ArchiveRef, name: string, write: WriteOptions, password: string | null, limits: Limits): Promise<Created | null>
  digest(job: Job, input: InputRef): Promise<string>
  cancel(job: string): void
  openUrl(url: string): void
  desktop: DesktopTools | null
}

export interface DesktopTools {
  pickDestination(): Promise<string | null>
  reveal(path: string): void
  edit(job: Job, archive: ArchiveRef, write: WriteOptions, change: { remove: string[]; add: InputRef[] }, limits: Limits): Promise<void>
  repair(job: Job, archive: ArchiveRef): Promise<{ recovered: string[]; lost: string[]; path: string } | null>
  duplicates(job: Job, folders: InputRef[]): Promise<DuplicateGroup[]>
  startService(): Promise<{ url: string; token: string }>
  stopService(): Promise<void>
}
