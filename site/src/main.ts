import './fonts.css'
import './site.css'
import './pages.css'
import './legal.css'
import './gabarit.css'
import './hero.css'
import './accueil.css'
import './essai.css'
import { initA11y, initMega, initProgress, initSmartHeader } from './gabarit.ts'
import { initActiveSection, initBackToTop, initCurrentPage, initHeaderScroll, initMobileMenu } from './nav.ts'
import { initScrollableRegions } from './tables.ts'
import { initDownloads } from './telecharger.ts'

const root = document.documentElement
const toggle = document.querySelector<HTMLButtonElement>('[data-theme-toggle]')
const showTheme = () => toggle?.setAttribute('aria-pressed', String(root.dataset.theme === 'dark'))
showTheme()
toggle?.addEventListener('click', () => {
  const theme = root.dataset.theme === 'dark' ? 'light' : 'dark'
  root.dataset.theme = theme
  try {
    localStorage.setItem('kzip-theme', theme)
  } catch {
    // Stockage refusé : le thème vaut pour cette page.
  }
  showTheme()
})

initMobileMenu()
initMega()
initSmartHeader()
initProgress()
initA11y()
initHeaderScroll()
initCurrentPage()
initActiveSection()
initBackToTop()
initScrollableRegions()
initDownloads()

// La valise se prépare une fois la page affichée ; en cas d'échec, l'image fixe reste en place.
const valise = document.querySelector<HTMLElement>('[data-valise]')
if (valise) {
  const prepare = () => void import('./valise/index.ts').then((m) => m.initValise(valise)).catch(() => undefined)
  addEventListener('load', () => ('requestIdleCallback' in window ? requestIdleCallback(prepare, { timeout: 2000 }) : setTimeout(prepare, 300)))
}

const demo = document.querySelector<HTMLElement>('[data-essai]')
if (demo) void import('./essai.ts').then((m) => m.initEssai(demo))

const year = document.querySelector('[data-year]')
if (year) year.textContent = String(new Date().getFullYear())
