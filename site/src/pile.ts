// La pile : cinq couches qui se resserrent au défilement, jusqu'à former l'emblème.
// Une seule variable CSS (--tasse, de 0 à 1) pilote tout ; sans animation, la pile reste ouverte.

export function initPile(): void {
  const pile = document.querySelector<HTMLElement>('[data-pile]')
  if (!pile || matchMedia('(prefers-reduced-motion: reduce)').matches || document.documentElement.classList.contains('no-motion')) return
  const hero = pile.closest('section') ?? pile
  let queued = false
  const update = () => {
    queued = false
    const box = hero.getBoundingClientRect()
    const progress = Math.min(1, Math.max(0, -box.top / (box.height * 0.55)))
    pile.style.setProperty('--tasse', progress.toFixed(3))
  }
  addEventListener('scroll', () => {
    if (queued) return
    queued = true
    requestAnimationFrame(update)
  }, { passive: true })
  // Première image fermée, puis la pile s'ouvre : c'est le geste du produit.
  pile.style.setProperty('--tasse', '1')
  requestAnimationFrame(() => requestAnimationFrame(() => {
    pile.classList.add('est-prete')
    update()
  }))
}
