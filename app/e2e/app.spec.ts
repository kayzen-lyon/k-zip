import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import AxeBuilder from '@axe-core/playwright'
import { type Page, expect, test } from '@playwright/test'

const archive = (name: string) => resolve(import.meta.dirname, 'archives', name)

async function choose(page: Page, button: string, files: string | string[]) {
  const chooser = page.waitForEvent('filechooser')
  await page.getByRole('button', { name: button }).first().click()
  await (await chooser).setFiles(files)
}

const accessible = async (page: Page) => {
  const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze()
  expect(violations.map((v) => `${v.id} : ${v.nodes[0]?.html}`)).toEqual([])
}

test.beforeEach(async ({ page }) => {
  // Le sélecteur de dossier du système ne se pilote pas : on teste la voie « téléchargement ».
  await page.addInitScript(() => Reflect.deleteProperty(window, 'showDirectoryPicker'))
  await page.goto('')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Que voulez-vous faire ?')
})

test('ouvre une archive, parcourt et prévisualise', async ({ page }) => {
  await choose(page, 'Ouvrir une archive', archive('chantier.zip'))
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('chantier.zip')
  await page.getByRole('button', { name: 'Chantier Bellecour' }).click()
  await page.getByRole('button', { name: 'lisez-moi.txt' }).click()
  await expect(page.getByRole('dialog')).toContainText('voici les pièces du chantier')
  await accessible(page)
  await page.getByRole('button', { name: 'Fermer' }).last().click()
  await page.getByRole('searchbox').fill('015')
  await expect(page.getByRole('button', { name: /devis-015/ })).toBeVisible()
  await accessible(page)
})

test('extrait un ZIP propre', async ({ page }) => {
  await choose(page, 'Décompresser', archive('chantier.zip'))
  const download = page.waitForEvent('download')
  await page.getByRole('button', { name: 'Extraire les fichiers' }).click()
  expect((await download).suggestedFilename()).toBe('chantier (extrait).zip')
  await expect(page.getByText(/5 fichiers extraits/)).toBeVisible()
  await accessible(page)
})

test('signale une archive piégée et n’extrait pas le chemin dangereux', async ({ page }) => {
  await choose(page, 'Analyser', archive('facture-urgente.zip'))
  await page.getByRole('button', { name: 'Analyser cette archive' }).click()
  await expect(page.getByText('Chemin qui sort du dossier')).toBeVisible()
  await expect(page.locator('.verdict-label')).toHaveText('Suspect')
  await accessible(page)
})

test('crée une archive protégée puis la rouvre', async ({ page }) => {
  await page.getByRole('button', { name: /^Compresser/ }).click()
  await choose(page, 'Ajouter des fichiers', archive('chantier.zip'))
  await page.getByLabel(/Protéger par un mot de passe/).check()
  await page.getByLabel('Mot de passe', { exact: true }).fill('correct cheval pile')
  await page.getByLabel('Confirmer le mot de passe').fill('correct cheval pile')
  await accessible(page)
  const download = page.waitForEvent('download')
  await page.getByRole('button', { name: 'Créer l’archive' }).click()
  const file = await (await download).path()
  expect(readFileSync(file).subarray(0, 2).toString()).toBe('PK')

  await page.goto('')
  await choose(page, 'Ouvrir une archive', { name: 'secret.zip', mimeType: 'application/zip', buffer: readFileSync(file) } as never)
  await page.getByRole('button', { name: 'chantier.zip' }).waitFor()
  await page.getByRole('button', { name: 'Tout extraire' }).click()
  await page.getByRole('button', { name: 'Extraire les fichiers' }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('Mot de passe').fill('faux')
  await dialog.getByRole('button', { name: 'Utiliser ce mot de passe' }).click()
  await expect(dialog.getByRole('alert')).toContainText('refusé')
  await dialog.getByLabel('Mot de passe').fill('correct cheval pile')
  const again = page.waitForEvent('download')
  await dialog.getByRole('button', { name: 'Utiliser ce mot de passe' }).click()
  expect((await again).suggestedFilename()).toBe('chantier.zip')
})

test('ne parle à aucun autre serveur', async ({ page }) => {
  const outside: string[] = []
  page.on('request', (r) => {
    const { protocol, hostname } = new URL(r.url())
    if (protocol.startsWith('http') && hostname !== 'localhost') outside.push(r.url())
  })
  await choose(page, 'Ouvrir une archive', archive('chantier.zip'))
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('chantier.zip')
  expect(outside).toEqual([])
})
