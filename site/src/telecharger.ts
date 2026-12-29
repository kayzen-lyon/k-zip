// Téléchargement : le bouton nomme l'appareil du visiteur et mène droit au fichier.
// Sans script, la page propose Windows et la liste complète des appareils.

const system = (): string | null => {
  const agent = navigator.userAgent
  if (/android/i.test(agent)) return 'android'
  if (/iphone|ipad/i.test(agent)) return 'iphone'
  if (/windows/i.test(agent)) return 'windows'
  // Un iPad récent se présente comme un Mac, mais il a un écran tactile.
  if (/mac os/i.test(agent)) return navigator.maxTouchPoints > 1 ? 'iphone' : 'mac'
  return /linux/i.test(agent) ? 'linux' : null
}

const NAMES: Record<string, string> = { windows: 'Windows', mac: 'Mac', linux: 'Linux', android: 'Android', iphone: 'iPhone' }

const HELP: Record<string, string> = {
  windows: 'Windows affichera un avertissement au premier lancement.',
  android: "Android demandera d'autoriser l'installation.",
}

function nameButtons(): void {
  const key = system()
  const source = key ? document.querySelector<HTMLAnchorElement>(`[data-os="${key}"]`) : null
  document.querySelectorAll<HTMLAnchorElement>('[data-system]').forEach((button) => {
    if (!key) return
    button.href = source?.href ?? (key === 'windows' ? button.href : `/telecharger#${key === 'mac' ? 'macos' : key}`)
    const label = button.querySelector('[data-libelle]')
    if (label) label.textContent = key === 'iphone' ? 'Installer sur iPhone' : `Télécharger pour ${NAMES[key]}`
    const detail = button.querySelector('[data-detail]')
    if (detail && source?.dataset.detail) detail.textContent = source.dataset.detail
  })
}

/** Après le clic, la page dit ce qui va se passer : l'avertissement du système ne surprend plus. */
function explainFirstLaunch(): void {
  const help = document.querySelector<HTMLElement>('[data-quai-aide]')
  if (!help) return
  document.querySelector('[data-quai]')?.addEventListener('click', (event) => {
    const link = event.target instanceof Element ? event.target.closest('a') : null
    const key = link?.href.endsWith('.exe') ? 'windows' : link?.href.endsWith('.apk') ? 'android' : null
    if (!key) return
    const guide = document.createElement('a')
    guide.href = `/telecharger#${key}`
    guide.textContent = 'Voir comment faire'
    help.replaceChildren(`Le téléchargement commence. ${HELP[key]} `, guide)
    help.hidden = false
  })
}

/** Sur téléphone, une barre reprend le bouton dès que celui du haut a quitté l'écran. */
function initBar(): void {
  const bar = document.querySelector<HTMLElement>('[data-barre]')
  const watched = document.querySelectorAll('[data-quai], .cta-box, .kf')
  if (!bar || !document.querySelector('[data-quai]')) return
  const visible = new Set<Element>()
  const observer = new IntersectionObserver((entries) => {
    entries.forEach((entry) => (entry.isIntersecting ? visible.add(entry.target) : visible.delete(entry.target)))
    bar.hidden = visible.size > 0
    document.documentElement.classList.toggle('barre-visible', visible.size === 0)
  })
  watched.forEach((element) => observer.observe(element))
}

export function initDownloads(): void {
  nameButtons()
  explainFirstLaunch()
  initBar()
}
