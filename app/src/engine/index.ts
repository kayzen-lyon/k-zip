import type { Backend } from './backend.ts'

export * from './backend.ts'

export async function loadBackend(): Promise<Backend> {
  // Chaque version n'embarque que son moteur.
  if (import.meta.env.MODE === 'bureau') return (await import('./desktop.ts')).desktop
  return (await import('./web.ts')).web
}
