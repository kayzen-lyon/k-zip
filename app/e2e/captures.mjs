// Captures de l'application pour le site, en thème clair. L'aperçu doit tourner :
//   pnpm --filter @kzip/app exec vite preview --mode web --port 5319
import { mkdirSync } from 'node:fs'
import { resolve } from 'node:path'
import { chromium } from '@playwright/test'

const OUT = process.argv[2] ?? resolve(import.meta.dirname, '../../assets/captures')
const file = (name) => resolve(import.meta.dirname, 'archives', name)
mkdirSync(OUT, { recursive: true })

const browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM })

async function shoot(suffix, viewport, isMobile) {
  const context = await browser.newContext({ viewport, deviceScaleFactor: 2, isMobile, hasTouch: isMobile, locale: 'fr-FR', reducedMotion: 'reduce' })
  const page = await context.newPage()
  const open = async (button, name) => {
    const chooser = page.waitForEvent('filechooser')
    await page.getByRole('button', { name: button }).first().click()
    await (await chooser).setFiles(name)
  }
  const save = (name) => page.screenshot({ path: resolve(OUT, `${name}${suffix}.png`) })
  await page.goto('http://localhost:5319/app/')
  await page.getByRole('heading', { level: 1 }).waitFor()
  await save('accueil')
  await open('Ouvrir une archive', file('chantier.zip'))
  await page.getByRole('button', { name: 'Chantier Bellecour' }).click()
  await page.getByRole('button', { name: 'devis', exact: true }).waitFor()
  await save('explorateur')
  await page.getByRole('button', { name: 'Tout extraire' }).click()
  await page.getByRole('button', { name: 'Extraire les fichiers' }).waitFor()
  await save('extraction')
  await page.goto('http://localhost:5319/app/')
  await page.getByRole('button', { name: /^Compresser/ }).first().click()
  await open('Ajouter des fichiers', [file('chantier.zip'), file('facture-urgente.zip')])
  await page.getByLabel(/Protéger par un mot de passe/).check()
  await save('compression')
  await page.goto('http://localhost:5319/app/')
  await open('Analyser', file('facture-urgente.zip'))
  await page.getByRole('button', { name: 'Analyser cette archive' }).click()
  await page.locator('.verdict-label').waitFor()
  await page.getByRole('button', { name: 'Fermer' }).click()
  await page.evaluate(() => scrollTo(0, 0))
  await save('securite')
  if (!isMobile) {
    for (const [name, label] of [['parametres', 'Paramètres'], ['automatisation', 'Automatisation']]) {
      await page.getByRole('navigation').getByText(label, { exact: true }).click()
      await page.getByRole('heading', { level: 1, name: label }).waitFor()
      await save(name)
    }
  }
  await context.close()
}

await shoot('', { width: 1280, height: 800 }, false)
await shoot('-mobile', { width: 390, height: 844 }, true)
await browser.close()
