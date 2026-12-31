// Héros de l'accueil : la valise se remplit, se ferme et se tasse. Le film avance seul ; la réglette
// en forme de fermeture éclair l'ouvre et la ferme. Sans 3D ou sans JavaScript, l'image fixe reste en place.
import { borne } from './calcul.ts'
import { ACTES, DUREE, creeFilm } from './film.ts'

/** Instant de l'image fixe : le film démarre dessus. */
export const FIXE = 17.8
/** Le film entre la valise ouverte et pleine et la valise fermée ; l'instant `A_PLAT` ressemble à `CLOSE`. */
const PLEINE = 5.7
const CLOSE = 12.95
const A_PLAT = 20.22
const LECTURE = 'M4 2l10 6-10 6z'
const PAUSE = 'M3 2h3.5v12H3zM9.5 2H13v12H9.5z'
const LEGENDES = [
  ['Vos fichiers, en vrac', 'Photos, tableaux, documents, dossiers.'],
  ['Une seule archive, bien fermée', 'En ZIP ou en 7z, au choix.'],
  ['38\u00a0% de place gagnée', 'Exemple. Le gain dépend de vos fichiers.'],
  ['facture-urgente.zip\u00a0: suspect', 'Double extension trompeuse, chemin qui sort du dossier. Lisez le détail avant d’extraire.'],
  ['Et tout se rouvre', 'Vos fichiers ressortent tels quels.'],
] as const

export async function initValise(boite: HTMLElement): Promise<void> {
  const trouve = <E extends Element>(nom: string) => boite.querySelector<E>(`[data-valise-${nom}]`)!
  const toile = trouve<HTMLCanvasElement>('toile')
  const reglette = trouve<HTMLInputElement>('fermeture')
  const bouton = trouve<HTMLButtonElement>('pause')
  const titre = trouve<HTMLElement>('titre')
  const detail = trouve<HTMLElement>('detail')
  const gl = toile.getContext('webgl2', { alpha: true, antialias: true, powerPreference: 'low-power', failIfMajorPerformanceCaveat: true })
  if (!gl) return
  const logo = new Image()
  logo.src = '/logo.webp'
  await logo.decode()
  await document.fonts.load("800 80px 'Outfit Variable'", '−38 %')
  const film = await creeFilm(gl, logo)

  const racine = document.documentElement
  const systeme = matchMedia('(prefers-reduced-motion: reduce)')
  const reduit = () => systeme.matches || racine.classList.contains('no-motion')
  let temps = FIXE
  let image = 0
  let avant = 0
  let visible = false
  let enPause = false
  // Après un geste, la valise suit la réglette ; le film reprend au bout de six secondes.
  let voulu: number | null = null
  let geste = 0
  let densite = 2
  let mesure = { somme: 0, nombre: 0 }
  let legende = -1

  const montre = () => {
    film.dessine(temps)
    const acte = ACTES.filter((debut) => temps >= debut).length - 1
    // L'image fixe garde la légende écrite dans la page.
    if (temps !== FIXE && acte !== legende) [titre.textContent, detail.textContent] = LEGENDES[(legende = acte)]!
    if (voulu === null) reglette.value = String(100 * (temps < CLOSE ? borne((temps - PLEINE) / (CLOSE - PLEINE)) : 1 - borne(temps - A_PLAT)))
    reglette.setAttribute('aria-valuetext', Number(reglette.value) > 97 ? 'fermée' : Number(reglette.value) < 3 ? 'ouverte' : `fermée à ${Math.round(Number(reglette.value))} %`)
  }
  /** Rejoint l'instant voulu : vite hors de la fermeture, puis sans à-coup. */
  const rejoint = (d: number) => {
    if (temps >= PLEINE && temps <= CLOSE) temps += borne(voulu! - temps, -5 * d, 5 * d)
    else if (temps < A_PLAT && temps + 6 * d >= A_PLAT) temps = CLOSE
    else temps = (temps + 6 * d) % DUREE
  }
  /** Carte graphique lente : moins de points, puis arrêt sur image (le bouton relance le film). */
  const surveille = (ecart: number) => {
    if (ecart > 200) return
    mesure.somme += ecart
    if (++mesure.nombre < 60) return
    const moyenne = mesure.somme / 60
    mesure = { somme: 0, nombre: 0 }
    if (densite > 1 && moyenne > 24) {
      densite = 1
      taille()
    } else if (densite === 1 && moyenne > 60) enPause = true
  }
  const taille = () => {
    const d = Math.min(devicePixelRatio || 1, densite)
    const [l, h] = [Math.round(toile.clientWidth * d), Math.round(toile.clientHeight * d)]
    if (l && h && (toile.width !== l || toile.height !== h)) Object.assign(toile, { width: l, height: h })
  }
  const joue = (n: number) => {
    const ecart = n - avant
    const d = Math.min(ecart / 1000, 0.1)
    avant = n
    surveille(ecart)
    if (voulu !== null && n - geste > 6000) voulu = null
    if (voulu === null) temps = (temps + d) % DUREE
    else rejoint(d)
    montre()
    if (enPause) etat()
    else image = requestAnimationFrame(joue)
  }
  function etat() {
    cancelAnimationFrame(image)
    taille()
    film.nuit(racine.dataset.theme === 'dark')
    bouton.hidden = reduit()
    bouton.setAttribute('aria-pressed', String(enPause))
    bouton.querySelector('path')!.setAttribute('d', enPause ? LECTURE : PAUSE)
    if (reduit() || enPause || !visible || document.hidden) montre()
    else {
      avant = performance.now()
      image = requestAnimationFrame(joue)
    }
  }

  reglette.addEventListener('input', () => {
    voulu = PLEINE + (Number(reglette.value) / 100) * (CLOSE - PLEINE)
    geste = performance.now()
    if (!reduit() && !enPause) return
    temps = voulu
    montre()
  })
  bouton.addEventListener('click', () => {
    enPause = !enPause
    voulu = null
    mesure = { somme: 0, nombre: 0 }
    etat()
  })
  toile.addEventListener('webglcontextlost', () => {
    cancelAnimationFrame(image)
    boite.classList.remove('valise-prete')
    bouton.hidden = reglette.hidden = true
  })
  systeme.addEventListener('change', etat)
  document.addEventListener('visibilitychange', etat)
  new MutationObserver(etat).observe(racine, { attributes: true, attributeFilter: ['class', 'data-theme'] })
  new ResizeObserver(etat).observe(toile)
  new IntersectionObserver((entrees) => {
    visible = entrees.at(-1)?.isIntersecting ?? false
    etat()
  }).observe(toile)
  etat()
  reglette.hidden = false
  boite.classList.add('valise-prete')
}
