import { expect, it } from 'vitest'
import { en } from './en.ts'
import { fr } from './fr.ts'

const names = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort()

it('chaque traduction garde les mêmes variables', () => {
  for (const [key, text] of Object.entries(fr)) expect([key, names(en[key as keyof typeof fr])]).toEqual([key, names(text)])
})
