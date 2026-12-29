// Mur de captures du premier écran, en perspective. Monté après le premier affichage :
// le titre et le bouton de téléchargement restent prioritaires au chargement.

const SHOTS = ['accueil', 'securite', 'explorateur', 'compression', 'extraction', 'parametres', 'automatisation']
const COLUMNS = 5
const ROWS = 7

function build(host: HTMLElement): void {
  const grid = document.createElement('div')
  grid.className = 'mur-grille'
  for (let column = 0; column < COLUMNS; column += 1) {
    const cell = document.createElement('div')
    cell.className = 'mur-colonne'
    for (let row = 0; row < ROWS; row += 1) {
      const image = document.createElement('img')
      image.alt = ''
      image.width = 640
      image.height = 400
      image.decoding = 'async'
      image.src = `/captures/${SHOTS[(column * 3 + row) % SHOTS.length]}-640.webp`
      cell.append(image)
    }
    grid.append(cell)
  }
  host.append(grid)
}

export function initWall(): void {
  const host = document.querySelector<HTMLElement>('[data-mur]')
  if (!host) return
  const idle = () => ('requestIdleCallback' in window ? requestIdleCallback(() => build(host)) : setTimeout(() => build(host), 200))
  if (document.readyState === 'complete') idle()
  else addEventListener('load', idle, { once: true })
}
