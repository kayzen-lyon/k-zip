import { Directory, Filesystem } from '@capacitor/filesystem'
import { Share } from '@capacitor/share'
import type { OutputFile } from '@kzip/moteur'

const ROOT = 'K. Zip'

function base64(data: Uint8Array<ArrayBuffer>): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result).replace(/^[^,]*,/, ''))
    reader.onerror = () => reject(reader.error)
    reader.readAsDataURL(new Blob([data]))
  })
}

async function freeName(name: string): Promise<string> {
  const listing = await Filesystem.readdir({ path: ROOT, directory: Directory.Documents }).catch(() => ({ files: [] }))
  const taken = new Set(listing.files.map((f) => f.name.toLowerCase()))
  const [, stem = name, extension = ''] = /^(.+?)((?:\.tar)?\.\w+)?$/.exec(name) ?? []
  let free = name
  for (let n = 2; taken.has(free.toLowerCase()); n++) free = `${stem} (${n})${extension}`
  return free
}

/** Écrit dans Documents/K. Zip/<dossier>, visible depuis l'application Fichiers. */
export async function saveFolder(name: string, files: OutputFile[]): Promise<string> {
  const folder = `${ROOT}/${await freeName(name)}`
  for (const file of files) {
    await Filesystem.writeFile({
      path: `${folder}/${file.path}`, directory: Directory.Documents, recursive: true, data: await base64(file.data),
    })
  }
  return `Documents/${folder}`
}

/** Enregistre un fichier puis propose de l'envoyer ou de le ranger ailleurs. */
export async function saveFile(name: string, data: Uint8Array<ArrayBuffer>): Promise<string> {
  const path = `${ROOT}/${await freeName(name)}`
  const { uri } = await Filesystem.writeFile({
    path, directory: Directory.Documents, recursive: true, data: await base64(data),
  })
  // Fermer la feuille de partage n'est pas un échec : le fichier est déjà enregistré.
  await Share.share({ title: name, files: [uri] }).catch(() => undefined)
  return `Documents/${path}`
}
