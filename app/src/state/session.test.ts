import { expect, it } from 'vitest'
import { go, goBack, session } from './session.ts'

it('la touche Retour ferme le menu, revient à l’accueil, puis laisse Android agir', () => {
  go('settings')
  session.set({ menu: true })
  expect(goBack()).toBe(true)
  expect(session.get()).toMatchObject({ menu: false, route: 'settings' })
  expect(goBack()).toBe(true)
  expect(session.get().route).toBe('home')
  expect(goBack()).toBe(false)
})
