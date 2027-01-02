import type { ArchiveRef, Backend, InputRef, Inspection, Launch, ScanReport } from '../engine/backend.ts'
import { EngineError } from '../engine/backend.ts'
import { runJob } from './jobs.ts'
import { limitsOf, settings } from './settings.ts'
import { createStore } from './store.ts'

export const ROUTES = [
  'home', 'explorer', 'compress', 'extract', 'security', 'jobs', 'history', 'automation', 'settings', 'about',
] as const
export type Route = (typeof ROUTES)[number]

export interface OpenArchive {
  ref: ArchiveRef
  /** En mémoire vive seulement, le temps que l'archive reste ouverte. */
  password: string | null
  inspection: Inspection | null
  report: ScanReport | null
}

export interface Session {
  route: Route
  /** Menu « Plus » du téléphone. */
  menu: boolean
  archive: OpenArchive | null
  loading: boolean
  asking: 'first' | 'wrong' | null
  error: EngineError | null
  selection: ReadonlySet<number>
  inputs: InputRef[]
}

export const session = createStore<Session>({
  route: 'home', menu: false, archive: null, loading: false, asking: null, error: null, selection: new Set(), inputs: [],
})

export function go(route: Route): void {
  session.set({ route, menu: false, error: null })
}

/** Touche Retour : ferme le menu, puis revient à l'accueil. Faux s'il n'y a rien à fermer. */
export function goBack(): boolean {
  const { route, menu } = session.get()
  if (menu) session.set({ menu: false })
  else if (route !== 'home') go('home')
  else return false
  return true
}

const needsPassword = (code: string) => code === 'password_required' || code === 'bad_password'

/** Lit l'archive ; si elle cache ses noms, demande le mot de passe et recommence. */
export async function load(backend: Backend, ref: ArchiveRef, password: string | null = null): Promise<void> {
  session.set({
    archive: { ref, password, inspection: null, report: null },
    loading: true, asking: null, error: null, selection: new Set(),
  })
  try {
    const inspection = await backend.inspect(ref, password, limitsOf(settings.get()))
    if (session.get().archive?.ref.id !== ref.id) return
    session.set({ archive: { ref, password, inspection, report: null }, loading: false })
  } catch (cause) {
    const error = EngineError.from(cause)
    if (needsPassword(error.code)) session.set({ loading: false, asking: error.code === 'bad_password' ? 'wrong' : 'first' })
    else session.set({ loading: false, error, archive: null })
  }
}

let resume: ((password: string) => Promise<void>) | null = null

/** Lance `run` avec le mot de passe connu ; s'il manque ou se trompe, le redemande. */
export async function withPassword(run: (password: string | null) => Promise<unknown>): Promise<void> {
  const archive = session.get().archive
  if (!archive) return
  const encrypted = archive.inspection?.summary.encrypted ?? false
  resume = async (password) => {
    session.set((s) => ({ asking: null, archive: s.archive && { ...s.archive, password } }))
    await withPassword(run)
  }
  if (encrypted && archive.password === null) {
    session.set({ asking: 'first' })
    return
  }
  try {
    await run(archive.password)
    resume = null
  } catch (cause) {
    const { code } = EngineError.from(cause)
    if (needsPassword(code)) session.set({ asking: code === 'bad_password' ? 'wrong' : 'first' })
    // Les autres erreurs sont déjà annoncées par le suivi du travail.
  }
}

export async function answerPassword(backend: Backend, password: string): Promise<void> {
  const { archive } = session.get()
  if (!archive) return
  if (!archive.inspection) return load(backend, archive.ref, password)
  await resume?.(password)
}

export function refusePassword(): void {
  resume = null
  session.set((s) => ({ asking: null, archive: s.archive?.inspection ? s.archive : null }))
}

/** Reconnaît une archive à son nom ; le moteur vérifiera ensuite son contenu. */
export function looksLikeArchive({ name, directory }: InputRef): boolean {
  return !directory && /\.(zip|7z|rar|tar|t?gz|t?bz2|t?xz|t?zst|lz4|br|lzma|cab|iso|ar|deb|cpio|rpm|lha|lzh|jar|apk|epub|001)$/i.test(name)
}

/** Analyse l'archive ouverte ; le suivi des travaux annonce déjà les erreurs. */
export async function scanArchive(backend: Backend): Promise<void> {
  const { archive } = session.get()
  if (!archive?.inspection) return
  const { ref, password } = archive
  const report = await runJob(
    { key: 'job.scan', params: { name: ref.name } },
    (job) => backend.scan(job, ref, password, limitsOf(settings.get())),
    (r) => ({ text: { key: `verdict.${r.verdict}` } }),
  ).catch(() => null)
  session.set((s) => (report && s.archive?.ref.id === ref.id ? { archive: { ...s.archive, report } } : {}))
}

const ROUTE_OF: Record<Launch['action'], Route> = {
  open: 'explorer', extract: 'extract', scan: 'security', compress: 'compress',
}

/** Une archive seule s'ouvre ; tout le reste part en compression. */
export function receive(backend: Backend, { action, items }: Launch): void {
  const [first] = items
  if (!first) return
  if (action !== 'compress' && items.length === 1 && (action !== 'open' || looksLikeArchive(first))) {
    go(ROUTE_OF[action])
    void load(backend, backend.asArchive(first)).then(() => (action === 'scan' ? scanArchive(backend) : undefined))
    return
  }
  session.set((s) => ({ route: 'compress', error: null, inputs: [...s.inputs, ...items] }))
}
