import type { OutputFile } from '@kzip/moteur'

/** Fichiers choisis dans un navigateur : chemin relatif et contenu. */
export interface LocalFile {
  path: string
  file: File
}

/** Ouvre le sélecteur du navigateur. L'annulation rend une liste vide. */
export function choose(options: { multiple?: boolean; folder?: boolean }): Promise<File[]> {
  return new Promise((resolve) => {
    const input = document.createElement('input')
    input.type = 'file'
    input.multiple = options.multiple ?? false
    input.webkitdirectory = options.folder ?? false
    input.onchange = () => resolve([...(input.files ?? [])])
    input.oncancel = () => resolve([])
    input.click()
  })
}

const asFile = (entry: FileSystemFileEntry) => new Promise<File>((ok, no) => entry.file(ok, no))
const readBatch = (reader: FileSystemDirectoryReader) =>
  new Promise<FileSystemEntry[]>((ok, no) => reader.readEntries(ok, no))

async function walk(entry: FileSystemEntry, parent: string): Promise<LocalFile[]> {
  const path = parent + entry.name
  if (entry.isFile) return [{ path, file: await asFile(entry as FileSystemFileEntry) }]
  const reader = (entry as FileSystemDirectoryEntry).createReader()
  const found: LocalFile[] = []
  // Le navigateur rend un dossier par paquets de cent entrées.
  for (let batch = await readBatch(reader); batch.length > 0; batch = await readBatch(reader)) {
    for (const child of batch) found.push(...(await walk(child, `${path}/`)))
  }
  return found
}

/** Un groupe par élément déposé ; les dossiers sont parcourus. */
export async function fromDrop(data: DataTransfer): Promise<{ name: string; directory: boolean; files: LocalFile[] }[]> {
  // La liste se vide dès la première attente : on la copie tout de suite.
  const entries = [...data.items].map((i) => i.webkitGetAsEntry()).filter((e) => e !== null)
  return Promise.all(
    entries.map(async (entry) => ({ name: entry.name, directory: entry.isDirectory, files: await walk(entry, '') })),
  )
}

export function download(name: string, data: Uint8Array<ArrayBuffer>): void {
  const url = URL.createObjectURL(new Blob([data], { type: 'application/octet-stream' }))
  const link = document.createElement('a')
  link.href = url
  link.download = name
  link.click()
  setTimeout(() => URL.revokeObjectURL(url), 60_000)
}

type Picker = (options: { mode: 'readwrite' }) => Promise<FileSystemDirectoryHandle>

export const canWriteFolder = () => 'showDirectoryPicker' in window

/** Doit suivre un clic de près : le navigateur le refuse sinon. */
export async function chooseFolder(): Promise<FileSystemDirectoryHandle | null> {
  try {
    return await (window as unknown as { showDirectoryPicker: Picker }).showDirectoryPicker({ mode: 'readwrite' })
  } catch (cause) {
    if (cause instanceof DOMException && cause.name === 'AbortError') return null
    throw cause
  }
}

async function exists(parent: FileSystemDirectoryHandle, name: string): Promise<boolean> {
  for await (const key of parent.keys()) if (key.toLowerCase() === name.toLowerCase()) return true
  return false
}

/** Crée toujours un dossier neuf : rien de ce qui existe n'est jamais remplacé. */
export async function newFolder(parent: FileSystemDirectoryHandle, name: string): Promise<FileSystemDirectoryHandle> {
  let free = name
  for (let n = 2; await exists(parent, free); n++) free = `${name} (${n})`
  return parent.getDirectoryHandle(free, { create: true })
}

export async function writeInto(root: FileSystemDirectoryHandle, file: OutputFile): Promise<void> {
  const parts = file.path.split('/')
  const name = parts.pop() ?? 'fichier'
  let folder = root
  for (const part of parts) folder = await folder.getDirectoryHandle(part, { create: true })
  const stream = await (await folder.getFileHandle(name, { create: true })).createWritable()
  await stream.write(file.data)
  await stream.close()
}
