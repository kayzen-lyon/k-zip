import { App } from '@capacitor/app'
import { Directory, Filesystem } from '@capacitor/filesystem'
import { Share } from '@capacitor/share'
import type { OutputFile } from '@kzip/moteur'
import { EngineError } from './backend.ts'

const ROOT = 'K. Zip'
const directory = Directory.Documents
/** Multiple de 3 : chaque morceau encodé se colle au suivant sans remplissage. */
export const CHUNK = 3 * 1024 * 1024
/** Android cache les fichiers d'une ancienne installation : un nom « libre » peut être refusé. */
const ATTEMPTS = 3

function base64(data: Uint8Array<ArrayBuffer>): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result).replace(/^[^,]*,/, ''))
    reader.onerror = () => reject(reader.error)
    reader.readAsDataURL(new Blob([data]))
  })
}

async function* freeNames(name: string): AsyncGenerator<string> {
  const listing = await Filesystem.readdir({ path: ROOT, directory }).catch(() => ({ files: [] }))
  const taken = new Set(listing.files.map((f) => f.name.toLowerCase()))
  const [, stem = name, extension = ''] = /^(.+?)((?:\.tar)?\.\w+)?$/.exec(name) ?? []
  for (let n = 1, given = 0; given < ATTEMPTS; n++) {
    const free = n === 1 ? name : `${stem} (${n})${extension}`
    if (taken.has(free.toLowerCase())) continue
    given++
    yield free
  }
}

/** Essaie `claim` sur les noms libres, l'un après l'autre. */
async function claimName<T>(name: string, claim: (path: string) => Promise<T>): Promise<{ path: string; value: T }> {
  let refusal: unknown
  for await (const free of freeNames(name)) {
    const path = `${ROOT}/${free}`
    try {
      return { path, value: await claim(path) }
    } catch (cause) {
      refusal = cause
    }
  }
  throw refusal
}

const begin = async (path: string, data: Uint8Array<ArrayBuffer>) =>
  Filesystem.writeFile({ path, directory, recursive: true, data: await base64(data.subarray(0, CHUNK)) })

/** La suite du fichier, par morceaux : un gros fichier d'un bloc épuiserait la mémoire. */
async function finish(path: string, data: Uint8Array<ArrayBuffer>): Promise<void> {
  for (let at = CHUNK; at < data.length; at += CHUNK) {
    await Filesystem.appendFile({ path, directory, data: await base64(data.subarray(at, at + CHUNK)) })
  }
}

const notSaved = () => new EngineError('io', 'Libérez de la place sur l’appareil, puis recommencez.')

/** Écrit dans Documents/K. Zip/<dossier>, visible depuis l'application Fichiers. */
export async function saveFolder(
  name: string, files: OutputFile[], onFile: (path: string, done: number) => void = () => undefined,
): Promise<string> {
  // `mkdir` échoue si le dossier existe : celui-ci est bien le nôtre, on peut l'effacer après un échec.
  const { path: folder } = await claimName(name, (path) => Filesystem.mkdir({ path, directory, recursive: true }))
    .catch(() => { throw notSaved() })
  try {
    for (const [n, file] of files.entries()) {
      const path = `${folder}/${file.path}`
      await begin(path, file.data)
      await finish(path, file.data)
      onFile(file.path, n + 1)
    }
  } catch {
    await Filesystem.rmdir({ path: folder, directory, recursive: true }).catch(() => undefined)
    throw notSaved()
  }
  return `Documents/${folder}`
}

/** Enregistre un fichier puis propose de l'envoyer ou de le ranger ailleurs. */
export async function saveFile(name: string, data: Uint8Array<ArrayBuffer>): Promise<string> {
  const { path, value } = await claimName(name, (free) => begin(free, data)).catch(() => { throw notSaved() })
  try {
    await finish(path, data)
  } catch {
    await Filesystem.deleteFile({ path, directory }).catch(() => undefined)
    throw notSaved()
  }
  // Fermer la feuille de partage n'est pas un échec : le fichier est déjà enregistré.
  await Share.share({ title: name, files: [value.uri] }).catch(() => undefined)
  return `Documents/${path}`
}

/** Touche Retour d'Android : `back` rend faux quand il n'y a plus rien à fermer. */
export function listenBack(back: () => boolean): () => void {
  const listener = App.addListener('backButton', () => {
    // L'application se réduit sans se fermer : l'archive ouverte reste là.
    if (!back()) void App.minimizeApp()
  })
  return () => void listener.then((l) => l.remove())
}
