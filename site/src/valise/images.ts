// Héros de l'accueil : ce qui est imprimé sur les fichiers, l'étiquette et la sangle.

const feuille = (l: number, h: number, dessine: (c: CanvasRenderingContext2D) => void) => {
  const toile = document.createElement('canvas')
  toile.width = l
  toile.height = h
  dessine(toile.getContext('2d')!)
  return toile
}
const police = (taille: number, gras = 700) => `${gras} ${taille}px 'Outfit Variable', Outfit, system-ui, sans-serif`
const plein = (c: CanvasRenderingContext2D, couleur: string, x: number, y: number, l: number, h: number, r = 0) => {
  c.fillStyle = couleur
  c.beginPath()
  c.roundRect(x, y, l, h, r)
  c.fill()
}

/** Une page de texte : titre, paragraphes, encadré. */
export const document_ = () => feuille(384, 544, (c) => {
  plein(c, '#fdfcf9', 0, 0, 384, 544)
  plein(c, '#1f3b61', 40, 44, 200, 26, 4)
  plein(c, '#9fb0c6', 40, 84, 128, 11, 4)
  const ligne = (y: number, l: number) => plein(c, '#b9c2ce', 40, y, l, 9, 4)
  ;[304, 296, 300, 210].forEach((l, k) => ligne(126 + k * 21, l))
  plein(c, '#e6edf5', 40, 226, 304, 104, 8)
  plein(c, '#5d83b3', 58, 244, 74, 68, 6)
  ;[180, 172, 120].forEach((l, k) => plein(c, '#a9bad0', 150, 250 + k * 22, l, 9, 4))
  ;[302, 290, 304, 296, 160].forEach((l, k) => ligne(354 + k * 21, l))
  plein(c, '#b98a3a', 250, 486, 94, 12, 4)
})

/** Un tableau : en-têtes, lignes, colonne colorée et petit graphique. */
export const tableau = () => feuille(544, 384, (c) => {
  plein(c, '#fdfdfb', 0, 0, 544, 384)
  plein(c, '#2c7a62', 0, 0, 544, 46)
  plein(c, '#e5efe9', 0, 46, 60, 338)
  for (let l = 0; l < 9; l++) {
    const y = 46 + l * 38
    c.fillStyle = '#cfd8d4'
    c.fillRect(0, y, 544, 2)
    if (l === 8) continue
    plein(c, '#8aa79b', 18, y + 14, 24, 10, 3)
    ;[66, 52, 74, 44].forEach((w, k) => plein(c, k === 3 ? ['#7bb59e', '#e0b04a', '#7bb59e', '#cf7350'][l % 4]! : '#a9b4b2', 80 + k * 76, y + 13, Math.max(22, w - ((l * 13 + k * 7) % 28)), 12, 3))
  }
  for (let k = 0; k < 7; k++) c.fillRect(60 + k * 76, 46, 2, 338)
  plein(c, '#ffffff', 372, 104, 148, 196, 8)
  ;[62, 98, 80, 132, 156].forEach((h, k) => plein(c, k === 4 ? '#2c7a62' : '#9ccab8', 388 + k * 25, 288 - h, 17, h, 3))
  ;[110, 184, 262, 336, 412, 488].forEach((x) => plein(c, '#bfe0d3', x, 18, 34, 11, 3))
})

/** Une photo tirée sur papier : marge blanche autour de l'image. */
export const tirage = (image: HTMLCanvasElement) => feuille(544, 416, (c) => {
  plein(c, '#fffefb', 0, 0, 544, 416)
  c.drawImage(image, 22, 22, 500, 372)
})

export const chemise = () => feuille(384, 288, (c) => {
  plein(c, '#dda84a', 0, 0, 384, 288)
  c.globalAlpha = 0.14
  for (let k = 0; k < 900; k++) plein(c, k % 2 ? '#fff' : '#7a5416', (k * 97) % 384, (k * 61) % 288, 14, 1)
  c.globalAlpha = 1
  plein(c, '#fdf8ec', 118, 104, 148, 80, 8)
  plein(c, '#1f3b61', 136, 124, 112, 14, 4)
  plein(c, '#b9c2ce', 136, 150, 80, 10, 4)
})

export const ETIQUETTE = [320, 416] as const
/** L'étiquette : seul le chiffre change pendant que la valise se tasse. */
export const etiquette = (toile: HTMLCanvasElement, gain: number) => {
  const c = toile.getContext('2d')!
  plein(c, '#fbf4e6', 0, 0, 320, 416)
  c.strokeStyle = '#c9a468'
  c.lineWidth = 4
  c.beginPath()
  c.roundRect(16, 16, 288, 384, 22)
  c.stroke()
  // Deux flèches qui se rejoignent : la compression.
  c.strokeStyle = '#1f3b61'
  c.lineWidth = 13
  c.lineCap = c.lineJoin = 'round'
  c.stroke(new Path2D('M160 112v50m-26-24 26 26 26-26M160 268v-50m-26 24 26-26 26 26M92 190h136'))
  c.fillStyle = '#1f3b61'
  c.textAlign = 'center'
  c.font = police(88, 800)
  c.fillText(`−${gain} %`, 158, 362)
}

export const sangle = () => feuille(512, 128, (c) => {
  plein(c, '#f3bd49', 0, 0, 512, 128)
  c.fillStyle = '#132944'
  c.font = police(72, 800)
  c.fillText('SUSPECT', 142, 90)
  c.fill(new Path2D('M80 24 130 104H30Z'))
  c.fillStyle = '#f3bd49'
  c.fill(new Path2D('M74 52h12l-2 27h-8zM75 85h10v10H75z'))
  c.fillStyle = '#132944'
  c.fillRect(0, 8, 512, 6)
  c.fillRect(0, 114, 512, 6)
})
