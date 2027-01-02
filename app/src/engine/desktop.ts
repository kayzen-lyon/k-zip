import { Channel, invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open, save } from '@tauri-apps/plugin-dialog'
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener'
import {
  type ArchiveRef, type Backend, EngineError, type InputRef, type Job, type Launch, type Progress,
} from './backend.ts'

const SERVICE_PORT = 7319

async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  try {
    return await invoke<T>(command, args)
  } catch (cause) {
    if (typeof cause === 'object' && cause !== null && 'code' in cause && 'message' in cause) {
      throw new EngineError(String(cause.code), String(cause.message))
    }
    throw EngineError.from(cause)
  }
}

function follow<T>(job: Job, command: string, args: Record<string, unknown>): Promise<T> {
  const progress = new Channel<Progress>()
  progress.onmessage = job.onProgress
  return call(command, { ...args, job: job.id, progress })
}

interface Item {
  path: string
  name: string
  size: number
  directory: boolean
}

async function describe(paths: string[]): Promise<InputRef[]> {
  const items = await call<Item[]>('describe', { paths })
  return items.map((i) => ({ id: i.path, name: i.name, size: i.size, directory: i.directory }))
}

const asArchive = (input: InputRef): ArchiveRef => ({
  id: input.id, name: input.name, size: input.size, path: input.id,
})

const folderOf = (path: string) => path.replace(/[\\/][^\\/]*$/, '')
const nameOf = (path: string) => path.replace(/^.*[\\/]/, '')

async function pick(options: { directory?: boolean; multiple?: boolean }): Promise<InputRef[]> {
  const chosen: string | string[] | null = await open(options)
  return chosen === null ? [] : describe([chosen].flat())
}

/** Demande le nom du fichier à écrire. Le système confirme lui-même un remplacement. */
async function destination(name: string): Promise<string | null> {
  const extension = /\.(tar\.\w+|\w+)$/.exec(name)?.[1] ?? 'zip'
  return save({ defaultPath: name, filters: [{ name: extension, extensions: [extension] }] })
}

export const desktop: Backend = {
  kind: 'desktop',
  delivery: 'disk',
  formats: () => call('formats'),
  scanners: () => call('scanners'),
  async pickArchive() {
    const [first] = await pick({})
    return first ? asArchive(first) : null
  },
  pickFiles: () => pick({ multiple: true }),
  pickFolder: () => pick({ directory: true, multiple: true }),
  asArchive,
  onDrop({ over, drop }) {
    const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      over(payload.type === 'enter' || payload.type === 'over')
      if (payload.type === 'drop') void describe(payload.paths).then(drop)
    })
    return () => void stop.then((off) => off())
  },
  onBack: null,
  onLaunch(handler) {
    const take = async () => {
      const launches = await call<{ action: Launch['action']; paths: string[] }[]>('launches')
      for (const { action, paths } of launches) handler({ action, items: await describe(paths) })
    }
    void take()
    const stop = listen('launch', () => void take())
    return () => void stop.then((off) => off())
  },
  inspect: (archive, password, limits) => call('inspect', { path: archive.id, password, limits }),
  async preview(archive, index, password) {
    return new Uint8Array(await call<ArrayBuffer>('read', { path: archive.id, index, password }))
  },
  scan: (job, archive, password, limits) => follow(job, 'scan', { path: archive.id, password, limits }),
  test: (job, archive, password, limits) => follow(job, 'test', { path: archive.id, password, limits }),
  extract: (job, archive, options) =>
    follow(job, 'extract', {
      request: { ...options, path: archive.id, destination: options.destination ?? folderOf(archive.id) },
    }),
  async create(job, inputs, options) {
    const output = await destination(options.name)
    if (!output) return null
    const report = await follow<{ outputBytes: number; outputs: string[] }>(job, 'create', {
      request: { ...options, inputs: inputs.map((i) => i.id), output },
    })
    const path = report.outputs[0] ?? output
    return { name: nameOf(path), bytes: report.outputBytes, path }
  },
  async convert(job, archive, name, write, password, limits) {
    const output = await destination(name)
    if (!output) return null
    const report = await follow<{ outputBytes: number; skipped: string[] }>(job, 'convert', {
      request: { path: archive.id, output, password, write, limits },
    })
    return { name: nameOf(output), bytes: report.outputBytes, path: output, skipped: report.skipped.length }
  },
  digest: (job, input) => follow(job, 'digest', { path: input.id, algorithm: 'sha256' }),
  cancel: (job) => void call('cancel', { job }),
  openUrl: (url) => void openUrl(url),
  desktop: {
    pickDestination: () => open({ directory: true }),
    reveal: (path) => void revealItemInDir(path),
    async edit(job, archive, write, change, limits) {
      const request = { path: archive.id, write, remove: change.remove, rename: [], add: change.add.map((i) => i.id) }
      await follow(job, 'edit', { request, limits })
    },
    async repair(job, archive) {
      const output = await destination(archive.name.replace(/(\.zip)?$/i, ' (réparé).zip'))
      if (!output) return null
      const report = await follow<{ recovered: string[]; lost: string[] }>(job, 'repair', { path: archive.id, output })
      return { ...report, path: output }
    },
    duplicates: (job, folders) => follow(job, 'duplicates', { paths: folders.map((f) => f.id) }),
    startService: () => call('service_start', { port: SERVICE_PORT, root: null }),
    stopService: () => call('service_stop'),
  },
}
