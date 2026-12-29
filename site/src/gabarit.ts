// Enveloppe commune du groupe KAYZEN : en-tête intelligent, méga-menu, progression, accessibilité.

const reduced = () => matchMedia('(prefers-reduced-motion: reduce)').matches

/** Barre de progression de lecture, en haut de page. */
export function initProgress(): void {
  if (reduced()) return
  const bar = document.createElement('div')
  bar.className = 'scroll-progress'
  bar.setAttribute('aria-hidden', 'true')
  const fill = document.createElement('span')
  bar.append(fill)
  document.body.prepend(bar)
  let ticking = false
  const update = () => {
    ticking = false
    const max = document.documentElement.scrollHeight - innerHeight
    fill.style.transform = `scaleX(${max > 0 ? Math.min(1, scrollY / max) : 0})`
  }
  addEventListener('scroll', () => { if (!ticking) { ticking = true; requestAnimationFrame(update) } }, { passive: true })
  requestAnimationFrame(update)
}

/** En-tête intelligent : masqué en descendant, réapparaît en remontant. */
export function initSmartHeader(): void {
  const header = document.querySelector<HTMLElement>('[data-header]')
  if (!header) return
  let last = scrollY
  addEventListener('scroll', () => {
    const y = scrollY
    const delta = y - last
    if (Math.abs(delta) < 6) return
    const nav = header.querySelector<HTMLElement>('[data-nav]')
    const locked = nav?.dataset.open === 'true' || header.querySelector('[aria-expanded="true"]') !== null || header.querySelector(':focus-visible') !== null
    header.dataset.hidden = String(delta > 0 && y > 160 && !locked)
    last = y
  }, { passive: true })
}

/** Méga-menu « Groupe KAYZEN » : clic, survol (écran large), clavier, Échap. */
export function initMega(): void {
  const wrap = document.querySelector<HTMLElement>('[data-mega-wrap]')
  const trigger = wrap?.querySelector<HTMLButtonElement>('[data-mega-trigger]')
  const panel = wrap?.querySelector<HTMLElement>('[data-mega]')
  const desc = wrap?.querySelector<HTMLElement>('[data-mega-desc]')
  if (!wrap || !trigger || !panel) return
  const original = desc?.textContent ?? ''
  const setOpen = (open: boolean, returnFocus = false) => {
    trigger.setAttribute('aria-expanded', String(open))
    panel.hidden = !open
    if (!open && returnFocus) trigger.focus()
  }
  const isOpen = () => !panel.hidden
  const desktop = matchMedia('(min-width: 1241px) and (hover: hover)')
  // Écran large avec souris : le survol ouvre déjà le menu, le clic le garde ouvert (Échap le ferme).
  trigger.addEventListener('click', () => setOpen(desktop.matches ? true : !isOpen()))
  let timer: number | undefined
  wrap.addEventListener('mouseenter', () => { if (desktop.matches) { clearTimeout(timer); setOpen(true) } })
  wrap.addEventListener('mouseleave', () => { if (desktop.matches) timer = window.setTimeout(() => setOpen(false), 160) })
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && isOpen()) setOpen(false, true) })
  document.addEventListener('click', (e) => { if (isOpen() && !wrap.contains(e.target as Node)) setOpen(false) })
  wrap.addEventListener('focusout', (e) => { const next = (e as FocusEvent).relatedTarget as Node | null; if (next && !wrap.contains(next)) setOpen(false) })
  const show = (text: string) => { if (desc) desc.textContent = text }
  panel.querySelectorAll<HTMLAnchorElement>('a[data-desc]').forEach((a) => {
    const d = a.dataset.desc ?? ''
    a.addEventListener('mouseenter', () => show(d))
    a.addEventListener('focus', () => show(d))
    a.addEventListener('mouseleave', () => show(original))
  })
}

type A11y = { size: number; 'high-contrast': boolean; 'links-underlined': boolean; 'no-motion': boolean }
const A11Y_KEY = 'kzip-a11y'

/** Bouton accessibilité : taille du texte, contraste, liens soulignés, animations. */
export function initA11y(): void {
  const root = document.querySelector<HTMLElement>('[data-a11y]')
  const btn = root?.querySelector<HTMLButtonElement>('[data-a11y-btn]')
  const panel = root?.querySelector<HTMLElement>('[data-a11y-panel]')
  if (!root || !btn || !panel) return
  let state: A11y = { size: 0, 'high-contrast': false, 'links-underlined': false, 'no-motion': false }
  try {
    const raw = localStorage.getItem(A11Y_KEY)
    if (raw) state = { ...state, ...JSON.parse(raw) }
  } catch { /* stockage indisponible */ }
  const flags = ['high-contrast', 'links-underlined', 'no-motion'] as const
  type Flag = (typeof flags)[number]
  const apply = () => {
    const html = document.documentElement
    html.style.fontSize = state.size === 0 ? '' : state.size > 0 ? (state.size === 1 ? '112.5%' : '125%') : '90%'
    flags.forEach((k) => html.classList.toggle(k, state[k]))
    root.querySelectorAll<HTMLButtonElement>('[data-a11y-flag]').forEach((b) => b.setAttribute('aria-pressed', String(state[b.dataset.a11yFlag as Flag])))
    try { localStorage.setItem(A11Y_KEY, JSON.stringify(state)) } catch { /* ignoré */ }
  }
  apply()
  const setOpen = (open: boolean) => { panel.hidden = !open; btn.setAttribute('aria-expanded', String(open)) }
  btn.addEventListener('click', () => setOpen(Boolean(panel.hidden)))
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !panel.hidden) { setOpen(false); btn.focus() } })
  document.addEventListener('click', (e) => { if (!panel.hidden && !root.contains(e.target as Node)) setOpen(false) })
  root.querySelectorAll<HTMLButtonElement>('[data-a11y-size]').forEach((b) => b.addEventListener('click', () => {
    state = { ...state, size: Math.max(-1, Math.min(2, state.size + Number(b.dataset.a11ySize))) }
    apply()
  }))
  root.querySelectorAll<HTMLButtonElement>('[data-a11y-flag]').forEach((b) => b.addEventListener('click', () => {
    const k = b.dataset.a11yFlag as Flag
    state = { ...state, [k]: !state[k] }
    apply()
  }))
  root.querySelector('[data-a11y-reset]')?.addEventListener('click', () => {
    state = { size: 0, 'high-contrast': false, 'links-underlined': false, 'no-motion': false }
    apply()
  })
}
