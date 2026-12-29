import './fonts.css'
import './site.css'
import './pages.css'
import './legal.css'
import './gabarit.css'
import './pile.css'
import './essai.css'
import { initA11y, initMega, initProgress, initSmartHeader } from './gabarit.ts'
import { initActiveSection, initBackToTop, initCurrentPage, initHeaderScroll, initMobileMenu } from './nav.ts'
import { initPile } from './pile.ts'
import { initScrollableRegions } from './tables.ts'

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
initPile()

/** Le bouton principal nomme le système du visiteur. L'information reste dans la page. */
const agent = navigator.userAgent
const system = /android/i.test(agent) ? ['Android', 'android'] : /iphone|ipad/i.test(agent) ? ['iPhone', 'iphone'] : /windows/i.test(agent) ? ['Windows', 'windows']
  : /mac os/i.test(agent) ? ['macOS', 'macos'] : /linux/i.test(agent) ? ['Linux', 'linux'] : null
document.querySelectorAll<HTMLAnchorElement>('[data-system]').forEach((link) => {
  if (!system) return
  link.href = `/telecharger#${system[1]}`
  const label = link.querySelector('span')
  if (label) label.textContent = `Télécharger pour ${system[0]}`
})

const demo = document.querySelector<HTMLElement>('[data-essai]')
if (demo) void import('./essai.ts').then((m) => m.initEssai(demo))

const year = document.querySelector('[data-year]')
if (year) year.textContent = String(new Date().getFullYear())
