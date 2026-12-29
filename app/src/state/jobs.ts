import { EngineError, type Job, type Progress } from '../engine/backend.ts'
import type { Key, Params } from '../i18n/index.ts'
import { settings } from './settings.ts'
import { createStore } from './store.ts'

export interface Text {
  key: Key
  params?: Params
}

export type JobStatus = 'running' | 'done' | 'failed' | 'cancelled'

export interface JobEntry {
  id: string
  title: Text
  status: JobStatus
  at: number
  result: Text | null
  detail: string | null
  path: string | null
}

export interface RunningJob {
  id: string
  title: Text
  progress: Progress | null
}

export interface Outcome {
  text: Text
  path?: string | null
}

const HISTORY_MAX = 200

export const running = createStore<{ jobs: RunningJob[] }>({ jobs: [] })
export const history = createStore<{ entries: JobEntry[] }>({ entries: [] }, 'kzip.historique')
/** Dernier résultat, annoncé en bas de l'écran. */
export const notice = createStore<{ entry: JobEntry | null }>({ entry: null })

function finish(id: string, title: Text, end: Pick<JobEntry, 'status' | 'result' | 'detail' | 'path'>): void {
  const entry: JobEntry = { id, title, at: Date.now(), ...end }
  running.set(({ jobs }) => ({ jobs: jobs.filter((j) => j.id !== id) }))
  notice.set({ entry })
  if (settings.get().history) {
    history.set(({ entries }) => ({ entries: [entry, ...entries].slice(0, HISTORY_MAX) }))
  }
}

export const errorText = (error: EngineError): Text => ({ key: `error.${error.code}` as Key })

/**
 * Lance un travail suivi. `null` rendu par `run` : l'utilisateur a renoncé avant de
 * commencer, rien n'est consigné. Une erreur est annoncée puis relancée.
 */
export async function runJob<T>(title: Text, run: (job: Job) => Promise<T | null>, describe: (value: T) => Outcome): Promise<T | null> {
  const id = crypto.randomUUID()
  const onProgress = (progress: Progress) =>
    running.set(({ jobs }) => ({ jobs: jobs.map((j) => (j.id === id ? { ...j, progress } : j)) }))
  running.set(({ jobs }) => ({ jobs: [...jobs, { id, title, progress: null }] }))
  try {
    const value = await run({ id, onProgress })
    if (value === null) {
      running.set(({ jobs }) => ({ jobs: jobs.filter((j) => j.id !== id) }))
      return null
    }
    const { text, path = null } = describe(value)
    finish(id, title, { status: 'done', result: text, detail: null, path })
    return value
  } catch (cause) {
    const error = EngineError.from(cause)
    const cancelled = error.code === 'cancelled'
    finish(id, title, {
      status: cancelled ? 'cancelled' : 'failed',
      result: errorText(error),
      detail: cancelled ? null : error.message,
      path: null,
    })
    throw error
  }
}
