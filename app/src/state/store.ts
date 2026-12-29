import { useSyncExternalStore } from 'react'

export interface Store<T> {
  get(): T
  set(change: Partial<T> | ((now: T) => Partial<T>)): void
  use(): T
}

/** Un état partagé minimal, sans bibliothèque. Avec `key`, il survit au redémarrage. */
export function createStore<T extends object>(initial: T, key?: string): Store<T> {
  let value = key ? { ...initial, ...restore<T>(key) } : initial
  const listeners = new Set<() => void>()
  const get = () => value
  const subscribe = (listener: () => void) => {
    listeners.add(listener)
    return () => void listeners.delete(listener)
  }
  return {
    get,
    set(change) {
      value = { ...value, ...(typeof change === 'function' ? change(value) : change) }
      if (key) persist(key, value)
      listeners.forEach((l) => l())
    },
    use: () => useSyncExternalStore(subscribe, get),
  }
}

function restore<T>(key: string): Partial<T> {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(key) ?? '{}')
    return typeof parsed === 'object' && parsed !== null && !Array.isArray(parsed) ? (parsed as Partial<T>) : {}
  } catch {
    return {}
  }
}

function persist(key: string, value: unknown): void {
  try {
    localStorage.setItem(key, JSON.stringify(value))
  } catch {
    // Stockage refusé ou plein : le réglage vaut pour cette séance.
  }
}
