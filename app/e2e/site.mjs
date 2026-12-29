// Contrôle du site construit : erreurs, débordements, accessibilité et captures.
// node e2e/site.mjs <adresse> [dossier de captures]
import { chromium } from '@playwright/test'
import { AxeBuilder } from '@axe-core/playwright'

const [base = 'http://localhost:5318', out] = process.argv.slice(2)
const PAGES = ['/', '/telecharger', '/securite', '/developpeurs', '/mentions-legales', '/confidentialite', '/accessibilite']
const browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM })
let faults = 0
const fault = (...parts) => { faults += 1; process.stdout.write(`✗ ${parts.join(' ')}\n`) }

async function visit(size, path) {
  const context = await browser.newContext({ viewport: size, locale: 'fr-FR', reducedMotion: 'reduce' })
  const page = await context.newPage()
  page.on('console', (m) => m.type() === 'error' && fault(size.width, path, m.text()))
  page.on('pageerror', (e) => fault(size.width, path, String(e)))
  page.on('response', (r) => r.status() >= 400 && fault(r.status(), r.url()))
  page.on('request', (r) => { if (!r.url().startsWith(base) && !/^(data|blob):/.test(r.url())) fault('requête externe', r.url()) })
  await page.goto(base + path, { waitUntil: 'load' })
  const spill = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)
  if (spill > 0) fault(size.width, path, `déborde de ${spill} px`)
  const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze()
  violations.forEach((v) => fault(size.width, path, v.id, v.nodes.slice(0, 3).map((n) => `${n.target} ${n.any[0]?.message ?? ''}`).join(' | ')))
  if (path === '/') {
    await page.locator('[data-essai-piege]').click()
    await page.locator('.essai-verdict').waitFor({ timeout: 20000 })
    if ((await page.locator('.essai-verdict').innerText()) !== 'Suspect') fault('la démonstration ne signale pas l’archive piégée')
  }
  if (out) {
    await page.evaluate(async () => { for (let y = 0; y < document.body.scrollHeight; y += 600) { scrollTo(0, y); await new Promise((r) => setTimeout(r, 40)) } scrollTo(0, 0) })
    await page.waitForTimeout(300)
    await page.screenshot({ path: `${out}/s${size.width}${path.replace(/\W/g, '-')}.png`, fullPage: true })
  }
  await context.close()
}

const jobs = [{ width: 1440, height: 900 }, { width: 390, height: 844 }].flatMap((size) => PAGES.map((path) => [size, path]))
await Promise.all([0, 1, 2].map(async () => { for (let job = jobs.shift(); job; job = jobs.shift()) await visit(...job) }))
await browser.close()
process.stdout.write(faults ? `${faults} défaut(s)\n` : 'Site contrôlé : aucun défaut\n')
process.exitCode = faults ? 1 : 0
