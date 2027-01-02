import { Engine, type OpenedArchive, checkSize } from '@kzip/moteur'
import { type ArchiveRef, type Backend, EngineError, type InputRef, type Job, type Launch, type WriteOptions } from './backend.ts'
import { type LocalFile, canWriteFolder, choose, chooseFolder, download, fromDrop, newFolder, writeInto } from './files.ts'

const mobile = import.meta.env.MODE === 'mobile'
const engine = new Engine()
/** Contenu derrière chaque référence donnée à l'interface. */
const held = new Map<string, LocalFile[]>()
let opened: { id: string; archive: Promise<OpenedArchive> } | null = null
let running: string | null = null

function hold(name: string, files: LocalFile[], directory: boolean): InputRef {
  const id = crypto.randomUUID()
  held.set(id, files)
  return { id, name, size: files.reduce((n, f) => n + f.file.size, 0), directory }
}

const holdFile = (file: File) => hold(file.name, [{ path: file.name, file }], false)
const asArchive = (input: InputRef): ArchiveRef => ({ id: input.id, name: input.name, size: input.size, path: null })

function source(id: string): LocalFile[] {
  const files = held.get(id)
  if (!files) throw new EngineError('io', 'fichier introuvable')
  return files
}

/** Une seule archive reste ouverte : un onglet n'a pas la mémoire d'un ordinateur. */
async function openArchive(ref: ArchiveRef): Promise<OpenedArchive> {
  if (opened?.id === ref.id) return opened.archive
  await opened?.archive.then((a) => a.close()).catch(() => undefined)
  const [first] = source(ref.id)
  if (!first) throw new EngineError('unsupported_format', 'dossier vide')
  const archive = engine.open(ref.name, first.file)
  opened = { id: ref.id, archive }
  archive.catch(() => (opened = null))
  return archive
}

async function track<T>(job: Job, run: () => Promise<T>): Promise<T> {
  running = job.id
  try {
    return await run()
  } finally {
    running = null
  }
}

/** Nom de dossier tiré de l'archive. « ...zip » ne doit pas devenir « .. ». */
const stem = (name: string) => name.replace(/\.(tar\.\w+|\w+)$/i, '').replace(/[\\/:]/g, '_').replace(/^[.\s]+|[.\s]+$/g, '') || 'archive'

async function deliver(name: string, data: Uint8Array<ArrayBuffer>): Promise<string | null> {
  if (mobile) return (await import('./mobile.ts')).saveFile(name, data)
  download(name, data)
  return null
}

const plainZip: WriteOptions = {
  format: { container: 'zip', codec: null }, level: 6, password: null, encryptNames: false, zipMethod: 'deflate',
}

interface LaunchQueue {
  setConsumer(consumer: (params: { files: FileSystemFileHandle[] }) => void): void
}

export const web: Backend = {
  kind: mobile ? 'mobile' : 'web',
  delivery: mobile ? 'documents' : canWriteFolder() ? 'folder' : 'download',
  formats: () => engine.formats(),
  scanners: async () => [],
  async pickArchive() {
    const [file] = await choose({})
    return file ? asArchive(holdFile(file)) : null
  },
  pickFiles: async () => (await choose({ multiple: true })).map(holdFile),
  pickFolder: mobile
    ? null
    : async () => {
        const files = (await choose({ folder: true })).map((file) => ({ path: file.webkitRelativePath, file }))
        const name = files[0]?.path.split('/')[0]
        return name ? [hold(name, files, true)] : []
      },
  asArchive,
  onDrop({ over, drop }) {
    const stop = new AbortController()
    const on = <K extends 'dragover' | 'dragleave' | 'drop'>(type: K, run: (e: DragEvent) => void) =>
      window.addEventListener(type, run, { signal: stop.signal })
    on('dragover', (e) => {
      e.preventDefault()
      over(true)
    })
    on('dragleave', (e) => e.relatedTarget === null && over(false))
    on('drop', (e) => {
      e.preventDefault()
      over(false)
      if (e.dataTransfer) void fromDrop(e.dataTransfer).then((all) => drop(all.map((g) => hold(g.name, g.files, g.directory))))
    })
    return () => stop.abort()
  },
  onLaunch(handler) {
    // Application installée depuis le navigateur : double-clic sur une archive.
    const queue = (window as unknown as { launchQueue?: LaunchQueue }).launchQueue
    queue?.setConsumer(({ files }) => {
      void Promise.all(files.map((f) => f.getFile())).then((all) => {
        const launch: Launch = { action: 'open', items: all.map(holdFile) }
        if (all.length > 0) handler(launch)
      })
    })
    return () => undefined
  },
  onBack: mobile
    ? (back) => {
        const listening = import('./mobile.ts').then((m) => m.listenBack(back))
        return () => void listening.then((stop) => stop())
      }
    : null,
  inspect: async (archive, password) => (await openArchive(archive)).inspect(password),
  preview: async (archive, index, password) => (await openArchive(archive)).read(index, password),
  scan: (job, archive, password) => track(job, async () => (await openArchive(archive)).scan(password)),
  test: (job, archive, password) => track(job, async () => (await openArchive(archive)).test(password)),
  async extract(job, archive, options) {
    const parent = web.delivery === 'folder' ? await chooseFolder() : null
    if (web.delivery === 'folder' && !parent) return null
    return track(job, async () => {
      const { files, failures } = await (await openArchive(archive)).extract(options.selection ?? [], options.password)
      const bytes = files.reduce((n, f) => n + f.data.length, 0)
      const count = files.length
      // Un chemin dangereux est écarté exprès : ce n'est pas un fichier abîmé.
      const refused = failures.filter((f) => f.code === 'unsafe_path')
      const result = {
        files: count, bytes, renamed: [], notScanned: 0,
        failures: failures.filter((f) => f.code !== 'unsafe_path'),
        skipped: refused.map((f) => ({ path: f.path, reason: f.code, detail: f.message })),
      }
      const [only] = files
      if (!only) return { ...result, destination: null }
      if (mobile) {
        const { saveFolder } = await import('./mobile.ts')
        const destination = await saveFolder(stem(archive.name), files, (current, n) =>
          job.onProgress({ phase: 'extracting', current, doneBytes: n, totalBytes: count, doneFiles: n }))
        return { ...result, destination }
      }
      if (parent) {
        const folder = await newFolder(parent, stem(archive.name))
        for (const [n, file] of files.entries()) {
          await writeInto(folder, file)
          job.onProgress({ phase: 'extracting', current: file.path, doneBytes: n + 1, totalBytes: count, doneFiles: n + 1 })
        }
        return { ...result, destination: `${parent.name}/${folder.name}` }
      }
      if (count === 1) download(only.path.split('/').pop() ?? only.path, only.data)
      else download(`${stem(archive.name)} (extrait).zip`, await engine.create({ ...plainZip, level: 0 }, files))
      return { ...result, destination: null }
    })
  },
  create: (job, inputs, options) =>
    track(job, async () => {
      const locals = inputs.flatMap((i) => source(i.id))
      checkSize(locals.reduce((n, f) => n + f.file.size, 0))
      const files = await Promise.all(
        locals.map(async ({ path, file }) => ({
          path, data: new Uint8Array(await file.arrayBuffer()), modified: Math.floor(file.lastModified / 1000),
        })),
      )
      const data = await engine.create(options.write, files)
      const bytes = data.length
      return { name: options.name, bytes, path: await deliver(options.name, data) }
    }),
  convert: (job, archive, name, write, password) =>
    track(job, async () => {
      const data = await (await openArchive(archive)).convert(write, password)
      const bytes = data.length
      return { name, bytes, path: await deliver(name, data) }
    }),
  digest: (job, input) =>
    track(job, async () => {
      const [first] = source(input.id)
      if (!first) throw new EngineError('io', 'fichier introuvable')
      return engine.digest(first.file, 'sha256')
    }),
  cancel(job) {
    if (running !== job) return
    opened = null
    engine.stop()
  },
  openUrl: (url) => void window.open(url, '_blank', 'noopener'),
  desktop: null,
}
