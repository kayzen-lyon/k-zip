import { useSettings } from '../state/settings.ts'
import { en } from './en.ts'
import { type Key, fr } from './fr.ts'

export type { Key } from './fr.ts'
export type Params = Record<string, string | number>
export type Translate = (key: Key, params?: Params) => string

/** Ajouter une langue : un fichier typé `Record<Key, string>`, et une ligne ici. */
export const LANGUAGES = {
  fr: { label: 'Français', texts: fr as Record<Key, string> },
  en: { label: 'English', texts: en },
}
export type Language = keyof typeof LANGUAGES

export function translate(language: Language, key: Key, params: Params = {}): string {
  const text = LANGUAGES[language].texts[key].replaceAll('K. Zip', 'K.\u00a0Zip')
  return text.replace(/\{(\w+)\}/g, (all, name: string) => String(params[name] ?? all))
}

export const isKey = (key: string): key is Key => key in fr

export function useT(): Translate {
  const { language } = useSettings()
  return (key, params) => translate(language, key, params)
}
