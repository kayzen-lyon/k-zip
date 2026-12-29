import type { Limits } from '../engine/backend.ts'
import type { Language } from '../i18n/index.ts'
import { createStore } from './store.ts'

const GB = 1024 ** 3

export interface Settings {
  language: Language
  expert: boolean
  history: boolean
  reduceMotion: boolean
  limits: 'standard' | 'strict' | 'custom'
  custom: { totalGb: number; entries: number; ratio: number; seconds: number }
}

const store = createStore<Settings>(
  {
    language: typeof navigator !== 'undefined' && !navigator.language.startsWith('fr') ? 'en' : 'fr',
    expert: false,
    history: true,
    reduceMotion: false,
    limits: 'standard',
    custom: { totalGb: 200, entries: 1_000_000, ratio: 300, seconds: 0 },
  },
  'kzip.reglages',
)

export const settings = store
export const useSettings = store.use

/** Plafonds envoyés au moteur. Les valeurs absentes prennent son réglage standard. */
export function limitsOf({ limits, custom }: Settings): Limits {
  if (limits === 'strict') {
    // Mêmes valeurs que Limits::strict() dans crates/kzip-core/src/limits.rs.
    return {
      maxTotalBytes: 2 * GB, maxEntryBytes: GB, maxEntries: 50_000, maxRatio: 150,
      ratioFloorBytes: GB / 32, maxMemoryBytes: GB / 2, maxSeconds: 120,
    }
  }
  if (limits === 'custom') {
    const total = custom.totalGb * GB
    return { maxTotalBytes: total, maxEntryBytes: total, maxEntries: custom.entries, maxRatio: custom.ratio, maxSeconds: custom.seconds }
  }
  return {}
}
