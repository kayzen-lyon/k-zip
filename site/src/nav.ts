// Header behaviours: mobile menu, scrolled border, current page / section, back-to-top.

const prefersReducedMotion = () => matchMedia('(prefers-reduced-motion: reduce)').matches

/** Runs after the first frame is rendered, when reading layout no longer forces a synchronous reflow. */
const afterFirstFrame = (callback: () => void) => requestAnimationFrame(() => requestAnimationFrame(callback))

export function initMobileMenu(): void {
  const nav = document.querySelector<HTMLElement>('[data-nav]')
  const toggle = document.querySelector<HTMLButtonElement>('[data-menu-toggle]')
  if (!nav || !toggle) return

  const setOpen = (open: boolean, returnFocus = false) => {
    nav.dataset.open = String(open)
    toggle.setAttribute('aria-expanded', String(open))
    toggle.setAttribute('aria-label', open ? 'Fermer le menu' : 'Ouvrir le menu')
    if (!open && returnFocus) toggle.focus()
  }
  const isOpen = () => nav.dataset.open === 'true'

  toggle.addEventListener('click', () => setOpen(!isOpen()))
  nav.querySelectorAll('a').forEach((a) => a.addEventListener('click', () => setOpen(false)))
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && isOpen()) setOpen(false, true)
  })
  document.addEventListener('click', (event) => {
    const target = event.target as Node | null
    if (isOpen() && target && !nav.contains(target) && !toggle.contains(target)) setOpen(false)
  })
  // Leaving the mobile layout must not leave a stale open state behind.
  matchMedia('(min-width: 901px)').addEventListener('change', (e) => {
    if (e.matches) setOpen(false)
  })
}

export function initHeaderScroll(): void {
  const header = document.querySelector<HTMLElement>('.header')
  if (!header) return
  const onScroll = () => {
    header.dataset.scrolled = String(window.scrollY > 8)
  }
  window.addEventListener('scroll', onScroll, { passive: true })
  // Initial state read after the first frame: reading scrollY during start-up would force a
  // synchronous layout of the whole page.
  afterFirstFrame(onScroll)
}

const isHomePage = () => location.pathname === '/' || location.pathname === '/index.html'

/** Marks the link of the current page (subpages) with aria-current="page". */
export function initCurrentPage(): void {
  if (isHomePage()) return
  const path = location.pathname.replace(/\/$/, '')
  document.querySelectorAll<HTMLAnchorElement>('[data-nav] a[href^="/"]').forEach((a) => {
    const href = a.getAttribute('href') ?? ''
    if (!href.includes('#') && href.replace(/\/$/, '') === path) a.setAttribute('aria-current', 'page')
  })
}

/** Highlights the nav link of the home section currently in view. */
export function initActiveSection(): void {
  if (!isHomePage() || !('IntersectionObserver' in window)) return
  const links = new Map<string, HTMLAnchorElement>()
  document.querySelectorAll<HTMLAnchorElement>('[data-nav] a[href^="/#"]').forEach((a) => {
    const id = a.getAttribute('href')?.slice(2)
    if (id && document.getElementById(id)) links.set(id, a)
  })
  if (links.size === 0) return

  const setActive = (id: string | null) => {
    links.forEach((a, key) => {
      if (key === id) a.setAttribute('aria-current', 'location')
      else a.removeAttribute('aria-current')
    })
  }
  const inView = new Set<string>()
  const observer = new IntersectionObserver(
    (entries) => {
      entries.forEach((e) => (e.isIntersecting ? inView.add(e.target.id) : inView.delete(e.target.id)))
      const current = Array.from(links.keys()).filter((id) => inView.has(id)).pop()
      if (current) setActive(current)
      else setActive(null)
    },
    { rootMargin: '-45% 0px -50% 0px' },
  )
  links.forEach((_, id) => {
    const section = document.getElementById(id)
    if (section) observer.observe(section)
  })
}

export function initBackToTop(): void {
  const button = document.createElement('button')
  button.type = 'button'
  button.className = 'to-top'
  button.setAttribute('aria-label', 'Retour en haut')
  button.hidden = true
  const svgNs = 'http://www.w3.org/2000/svg'
  const svg = document.createElementNS(svgNs, 'svg')
  svg.setAttribute('width', '20')
  svg.setAttribute('height', '20')
  svg.setAttribute('viewBox', '0 0 24 24')
  svg.setAttribute('aria-hidden', 'true')
  const path = document.createElementNS(svgNs, 'path')
  path.setAttribute('d', 'M12 19V5m-6 6 6-6 6 6')
  path.setAttribute('fill', 'none')
  path.setAttribute('stroke', 'currentColor')
  path.setAttribute('stroke-width', '1.8')
  path.setAttribute('stroke-linecap', 'round')
  path.setAttribute('stroke-linejoin', 'round')
  svg.append(path)
  button.append(svg)
  document.body.append(button)

  const onScroll = () => {
    button.hidden = window.scrollY < 640
  }
  window.addEventListener('scroll', onScroll, { passive: true })
  afterFirstFrame(onScroll)

  button.addEventListener('click', () => {
    window.scrollTo({ top: 0, behavior: prefersReducedMotion() ? 'auto' : 'smooth' })
    document.querySelector<HTMLElement>('.header .logo')?.focus({ preventScroll: true })
  })
}
