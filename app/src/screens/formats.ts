import type { Format, WriteOptions } from '../engine/backend.ts'

/** Formats proposés à la création. La liste complète des formats lus vient du moteur. */
export const FORMATS = ['zip', '7z', 'tar.zst', 'tar.gz', 'tar.xz', 'tar'] as const
export type FormatName = (typeof FORMATS)[number]

export const canEncrypt = (name: string) => name === 'zip' || name === '7z'

export function toFormat(name: string): Format {
  const [container = 'zip', codec = null] = name.split('.')
  return { container, codec }
}

/** Nom du format s'il fait partie de ceux que l'on sait réécrire ici. */
export function formatOf({ container, codec }: Format): FormatName | null {
  const name = codec ? `${container}.${codec}` : container
  return FORMATS.find((f) => f === name) ?? null
}

export function writeOptions(name: string, change: Partial<WriteOptions> = {}): WriteOptions {
  return { format: toFormat(name), level: 6, password: null, encryptNames: false, zipMethod: 'deflate', ...change }
}
