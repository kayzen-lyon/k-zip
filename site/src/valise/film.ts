// Héros de l'accueil : le film de la valise (24 s, en boucle). Chaque image ne dépend que de l'instant `t`.
import { PAS, arrondi, base, boite, borne, croix, doux, etire, fois, mele, norme, optique, part, passe, plaque, pose, regarde, ressort, secousse, suit, trame, tourneX, tourneY, tourneZ, tube, type Forme, type Matrice, type Trio } from './calcul.ts'
import { A, B, DEBUT, FIN, TOUR, creeValise, type Etat, type Nappe, type Valise } from './coque.ts'
import { ETIQUETTE, chemise, document_, etiquette, sangle, tableau, tirage } from './images.ts'
import { OBJET, PHOTO, PORTEE, SOL, type Nuanceur } from './nuanceurs.ts'

export const DUREE = 24
/** Largeur sur hauteur de l'image fixe : la valise y tient toujours, quelle que soit la forme de la toile. */
export const CADRE = 1.02
/** Course du curseur dans le film : début et fin de la fermeture. */
export const FERME = [7.7, 12.1] as const
/** Début de chaque légende. */
export const ACTES = [0, 6.1, 12.6, 15.6, 19.4]

const lin = (hex: string): Trio => [1, 3, 5].map((k) => (parseInt(hex.slice(k, k + 2), 16) / 255) ** 2.2) as Trio
const pause = () => new Promise((suite) => setTimeout(suite))

/* Les fichiers : sorte, place dans la valise, sens. Ils s'empilent dans cet ordre. */
type Sorte = 'chemise' | 'document' | 'tableau' | 'mer' | 'plage'
const TAILLES: Record<Sorte, Trio> = { chemise: [0.72, 0.085, 0.53], document: [0.48, 0.085, 0.68], tableau: [0.68, 0.07, 0.48], mer: [0.62, 0.035, 0.475], plage: [0.62, 0.035, 0.475] }
const FICHIERS: [Sorte, number, number, number][] = [
  ['document', -0.95, 0.1, 0.06], ['chemise', 0.8, -0.1, -0.05], ['tableau', -0.72, -0.12, -0.09], ['document', 0.95, 0.05, 0.11], ['chemise', -0.75, 0.16, 0.1],
  ['mer', 0.72, 0.28, -0.12], ['document', -0.98, -0.02, -0.14], ['tableau', 0.66, -0.2, 0.08], ['plage', -0.55, 0.3, 0.16], ['document', 0.92, 0.12, -0.2],
  ['tableau', -0.42, -0.16, -0.12], ['chemise', 0.6, 0.02, 0.2], ['document', -0.88, 0.1, 0.3], ['tableau', 0.84, -0.14, -0.24], ['document', 0.5, 0.2, 0.42],
  ['mer', -0.62, 0.34, -0.1], ['plage', 0.86, 0.36, 0.2],
]
const CHUTE = 0.62
/** Hauteur des pieds, au dos : la valise debout ne repose pas sur sa fermeture. */
const PIED = 0.16
const arrivee = (k: number) => 0.45 + 4.3 * (k / FICHIERS.length) ** 0.82

interface Maillage {
  v: WebGLVertexArrayObject
  b: WebGLBuffer
  n: number
  combien: number
}
interface Matiere {
  genre: number
  c?: Trio
  k?: Trio
  /** Rugosité, métal, vernis, réglage propre à la matière. */
  r?: [number, number, number, number]
  z?: [number, number, number, number]
  image?: WebGLTexture
  ombre?: boolean
}
interface Objet extends Matiere {
  f: Maillage
  m: Matrice
}

export async function creeFilm(gl: WebGL2RenderingContext, logo: CanvasImageSource) {
  /* ── Programmes ── */
  const programme = ([sommets, pixels]: Nuanceur) => {
    const p = gl.createProgram()
    for (const [genre, source] of [[gl.VERTEX_SHADER, sommets], [gl.FRAGMENT_SHADER, pixels]] as const) {
      const s = gl.createShader(genre)!
      gl.shaderSource(s, `#version 300 es\nprecision highp float;\n${source}`)
      gl.compileShader(s)
      gl.attachShader(p, s)
    }
    gl.linkProgram(p)
    return p
  }
  const noms = { portee: PORTEE, sol: SOL, objet: OBJET, photo: PHOTO }
  const P = Object.fromEntries(Object.entries(noms).map(([nom, source]) => [nom, programme(source)])) as Record<keyof typeof noms, WebGLProgram>
  const parallele = gl.getExtension('KHR_parallel_shader_compile')
  for (const p of Object.values(P)) {
    while (parallele && !gl.isContextLost() && !gl.getProgramParameter(p, parallele.COMPLETION_STATUS_KHR)) await new Promise((suite) => setTimeout(suite, 16))
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getAttachedShaders(p)!.map((s) => gl.getShaderInfoLog(s)).join(' '))
  }
  const places = new Map<WebGLProgram, Record<string, WebGLUniformLocation | null>>()
  const u = (p: WebGLProgram, nom: string) => {
    let liste = places.get(p)
    if (!liste) places.set(p, (liste = {}))
    return (liste[nom] ??= gl.getUniformLocation(p, nom))
  }

  /* ── Tampons ── */
  const envoie = ({ s, i }: Forme, instances?: Float32Array, vivant = false): Maillage => {
    const v = gl.createVertexArray()
    gl.bindVertexArray(v)
    const b = gl.createBuffer()
    gl.bindBuffer(gl.ARRAY_BUFFER, b)
    gl.bufferData(gl.ARRAY_BUFFER, s, vivant ? gl.DYNAMIC_DRAW : gl.STATIC_DRAW)
    ;[3, 3, 4, 2].reduce((debut, taille, k) => {
      gl.enableVertexAttribArray(k)
      gl.vertexAttribPointer(k, taille, gl.FLOAT, false, PAS * 4, debut * 4)
      return debut + taille
    }, 0)
    let rendu = b
    if (instances) {
      rendu = gl.createBuffer()
      gl.bindBuffer(gl.ARRAY_BUFFER, rendu)
      gl.bufferData(gl.ARRAY_BUFFER, instances, gl.DYNAMIC_DRAW)
      for (let k = 0; k < 3; k++) {
        gl.enableVertexAttribArray(4 + k)
        gl.vertexAttribPointer(4 + k, 4, gl.FLOAT, false, 48, k * 16)
        gl.vertexAttribDivisor(4 + k, 1)
      }
    }
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer())
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, i, gl.STATIC_DRAW)
    gl.bindVertexArray(null)
    return { v, b: rendu, n: i.length, combien: instances ? instances.length / 12 : 0 }
  }
  const remplit = (m: Maillage, s: Float32Array) => {
    gl.bindBuffer(gl.ARRAY_BUFFER, m.b)
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, s)
  }
  const texture = (source: TexImageSource | null, l = 0, h = 0) => {
    const t = gl.createTexture()
    gl.bindTexture(gl.TEXTURE_2D, t)
    if (source) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source)
    else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, l, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null)
    gl.generateMipmap(gl.TEXTURE_2D)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)
    const fin = gl.getExtension('EXT_texture_filter_anisotropic')
    if (fin) gl.texParameterf(gl.TEXTURE_2D, fin.TEXTURE_MAX_ANISOTROPY_EXT, 8)
    return t
  }

  /* ── Images imprimées ── */
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true)
  const photo = (sujet: number) => {
    const t = texture(null, 500, 372)
    const f = gl.createFramebuffer()
    gl.bindFramebuffer(gl.FRAMEBUFFER, f)
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0)
    gl.viewport(0, 0, 500, 372)
    gl.useProgram(P.photo)
    gl.uniform1f(u(P.photo, 'uS'), sujet)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
    const points = new Uint8ClampedArray(500 * 372 * 4)
    gl.readPixels(0, 0, 500, 372, gl.RGBA, gl.UNSIGNED_BYTE, points)
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    gl.deleteFramebuffer(f)
    gl.deleteTexture(t)
    const toile = document.createElement('canvas')
    toile.width = 500
    toile.height = 372
    const c = toile.getContext('2d')!
    c.putImageData(new ImageData(points, 500, 372), 0, 0)
    // La carte graphique écrit de bas en haut.
    const droite = document.createElement('canvas')
    droite.width = 500
    droite.height = 372
    const d = droite.getContext('2d')!
    d.scale(1, -1)
    d.drawImage(toile, 0, -372)
    return tirage(droite)
  }
  // Relire une photo attend la carte graphique : une par tâche.
  const mer = texture(photo(0))
  await pause()
  const plage = texture(photo(1))
  await pause()
  const papiers = { document: texture(document_()), tableau: texture(tableau()), chemise: texture(chemise()), mer, plage }
  await pause()
  const ecusson = document.createElement('canvas')
  ecusson.width = ecusson.height = 256
  ecusson.getContext('2d')!.drawImage(logo, 0, 0, 256, 256)
  const marque = texture(ecusson)
  const carton = document.createElement('canvas')
  ;[carton.width, carton.height] = ETIQUETTE
  etiquette(carton, 0)
  const prix = texture(carton)
  let gainVu = 0
  const affiche = (gain: number) => {
    if (gain === gainVu) return
    etiquette(carton, (gainVu = gain))
    gl.bindTexture(gl.TEXTURE_2D, prix)
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, carton)
    gl.generateMipmap(gl.TEXTURE_2D)
  }
  const ruban = texture(sangle())

  /* ── Les deux archives : la valise, et la petite qui cache un piège ── */
  const dent = boite(0.0165, 0.038, 0.026, 0.011, undefined, 1)
  const point = boite(0.021, 0.006, 0.0062, 0.0058, undefined, 0)
  const habille = (valise: Valise) => {
    const nappe = (n: Nappe) => envoie(n, undefined, true)
    const { bas, haut, fond, doublure } = valise.nappes
    const f = {
      bas: nappe(bas), haut: nappe(haut), fond: nappe(fond), doublure: nappe(doublure),
      lisereBas: envoie(valise.liseres.bas, undefined, true), lisereHaut: envoie(valise.liseres.haut, undefined, true),
      dents: envoie(dent, valise.dents), coutures: envoie(point, valise.coutures),
    }
    let vu = ''
    return {
      valise, f,
      calcule(e: Etat) {
        // Rien ne bouge : la forme de l'image précédente suffit.
        const cle = Object.values(e).join()
        if (cle === vu) return
        vu = cle
        valise.calcule(e)
        remplit(f.bas, bas.s)
        remplit(f.haut, haut.s)
        remplit(f.fond, fond.s)
        remplit(f.doublure, doublure.s)
        remplit(f.lisereBas, valise.liseres.bas.s)
        remplit(f.lisereHaut, valise.liseres.haut.s)
        remplit(f.dents, valise.dents)
        remplit(f.coutures, valise.coutures)
      },
    }
  }
  const grande = habille(creeValise())
  await pause()
  const petite = habille(creeValise())
  await pause()

  /* ── Accessoires ── */
  const F = Object.fromEntries(Object.entries(TAILLES).map(([nom, [x, y, z]]) => [nom, envoie(boite(x, y, z, Math.min(0.018, y * 0.8), nom === 'mer' || nom === 'plage' ? (a, b) => a * a * 0.07 + b * b * 0.03 : () => 0))])) as Record<Sorte, Maillage>
  const arc = Array.from({ length: 25 }, (_, k): Trio => { const a = Math.PI * (k / 24); return [-0.46 * Math.sign(Math.cos(a)) * Math.abs(Math.cos(a)) ** 0.55, 0, 0.36 * Math.sin(a) ** 0.6] })
  const poignee = envoie(tube(arc, (k) => 0.05 + 0.022 * Math.sin(Math.PI * k) ** 0.5, 14, false, [0, 1, 0], 0.72))
  const anneau = envoie(tube(Array.from({ length: 20 }, (_, k): Trio => [Math.cos((k / 20) * 6.2832) * 0.07, Math.sin((k / 20) * 6.2832) * 0.07, 0]), () => 0.017, 8, true, [0, 0, 1]))
  const patte = envoie(boite(0.075, 0.09, 0.02, 0.016))
  const pied = envoie(boite(0.17, 0.07, PIED / 2, 0.03))
  const corps = envoie(plaque(arrondi([[-0.17, -0.05], [-0.02, -0.105], [0.13, -0.112], [0.165, -0.05], [0.165, 0.05], [0.13, 0.112], [-0.02, 0.105], [-0.17, 0.05]], 40, 2), null, 0.024, 0.014))
  const pont = envoie(tube(Array.from({ length: 13 }, (_, k): Trio => { const a = (k / 12) * Math.PI; return [-0.085 * Math.cos(a), 0, 0.02 + 0.062 * Math.sin(a) ** 0.7] }), () => 0.02, 8, false, [0, 1, 0]))
  const cadre = (l: number, h: number, b: number): [number, number][] => arrondi([[-l, b], [l, b], [l, h], [-l, h]], 32, 3)
  const tirette = envoie(plaque(cadre(0.058, 0.03, -0.25), cadre(0.028, -0.005, -0.075), 0.012, 0.008))
  const cuir = envoie(boite(0.05, 0.17, 0.017, 0.015))
  const carte = envoie(boite(0.36, 0.014, 0.468, 0.012))
  const oeillet = envoie(tube(Array.from({ length: 18 }, (_, k): Trio => [Math.cos((k / 18) * 6.2832) * 0.036, 0, Math.sin((k / 18) * 6.2832) * 0.036]), () => 0.012, 8, true, [0, 1, 0]))
  const lien = envoie(tube(Array.from({ length: 21 }, (_, k): Trio => { const a = (k / 20) * 6.2832; return [Math.sin(a) * 0.045, 0.012 * Math.cos(a), 0.13 * Math.cos(a)] }), () => 0.011, 7, true, [0, 1, 0]))
  // Sangle posée sur la fermeture de la petite archive.
  const tour = (() => {
    const s: number[] = []
    const valise = petite.valise
    valise.calcule({ angle: 0, course: 1, bas: 0.48, haut: 0.42, ventre: 0.05, dome: 0.1, bosses: 0, plis: 0 })
    for (const h of [-1, -0.94, 0.94, 1])
      for (let k = 0; k <= 160; k++) {
        const { p, t } = valise.bord(k / 160, false)
        const n: Trio = norme(croix(t, [0, 1, 0]))
        const e = Math.abs(h) === 1 ? 0.06 : 0.082
        s.push(p[0] + n[0] * e, p[1] + h * 0.3, p[2] + n[2] * e, ...n, (k / 160) * TOUR, h, 0, 0, 1, 0)
      }
    return envoie({ s: new Float32Array(s), i: trame(161, 4) })
  })()
  const plan = envoie({ s: new Float32Array([[-1, -1], [1, -1], [1, 1], [-1, 1]].flatMap(([x, z]) => [x!, 0, z!, 0, 1, 0, 0, 0, 0, 0, 0, 0])), i: new Uint16Array([0, 1, 2, 0, 2, 3]) })
  await pause()

  /* ── Ombre portée ── */
  const COTE = 1536
  const CLE = norme([-0.62, 1.15, 0.72])
  const carteOmbre = gl.createTexture()
  gl.bindTexture(gl.TEXTURE_2D, carteOmbre)
  gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, COTE, COTE)
  for (const sens of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, sens, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST)
  const compare = gl.createSampler()
  gl.samplerParameteri(compare, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE)
  gl.samplerParameteri(compare, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
  gl.samplerParameteri(compare, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
  const cadreOmbre = gl.createFramebuffer()
  gl.bindFramebuffer(gl.FRAMEBUFFER, cadreOmbre)
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, carteOmbre, 0)
  gl.drawBuffers([gl.NONE])
  gl.bindFramebuffer(gl.FRAMEBUFFER, null)
  const PROJECTEUR = fois(new Float32Array([1 / 3.7, 0, 0, 0, 0, 1 / 3.7, 0, 0, 0, 0, -1 / 9, 0, 0, 0, -1, 1]), regarde([CLE[0] * 9, 1.1 + CLE[1] * 9, CLE[2] * 9], [0, 1.1, 0]))

  /* ── Le film ── */
  let objets: Objet[] = []
  let nuit = false
  const met = (f: Maillage, m: Matrice, matiere: Matiere) => objets.push({ f, m, ...matiere })
  const LAITON: Matiere = { genre: 5, c: [0.95, 0.68, 0.3], r: [0.26, 1, 1, 0] }
  const CUIR: Matiere = { genre: 4, c: [0.6, 0.345, 0.165], r: [0.42, 0, 0.5, 0] }

  /** Pile : hauteur de chaque fichier une fois posé. */
  const pile: number[] = []
  const occupe: [number, number, number][] = []
  FICHIERS.forEach(([sorte, x, z]) => {
    const [l, h, p] = TAILLES[sorte]
    const sol = Math.max(0, ...occupe.filter((_, k) => { const [s, a, b] = FICHIERS[k]!; const [m, , n] = TAILLES[s]; return Math.abs(a - x) < (l + m) * 0.72 && Math.abs(b - z) < (p + n) * 0.8 }).map(([haut]) => haut))
    pile.push(sol + h)
    occupe.push([sol + h * 2, x, z])
  })
  const COMBLE = Math.max(...occupe.map(([h]) => h))

  function etatValise(t: number): Etat {
    const poses = FICHIERS.reduce((s, _, k) => s + passe(t, arrivee(k) + CHUTE, arrivee(k) + CHUTE + 0.25), 0) / FICHIERS.length
    const coups = FICHIERS.reduce((s, _, k) => s + secousse(t - arrivee(k) - CHUTE, 26, 8), 0)
    const course = t < 16 ? part(t, FERME[0], FERME[1]) : 1 - passe(t, 20.3, 21.1)
    const tire = t < 16 ? doux(course) * 0.65 + course * 0.35 : course
    const tasse = t < 16 ? borne(tire * 0.45 + 0.55 * ressort(t - 12.25, 11, 7)) : 1 - ressort(t - 20.35, 10, 6)
    const ouvre = 1.78
    const pose_ = 0.3
    let angle: number
    if (t < 6.1) angle = ouvre + coups * 0.012
    else if (t < 16) angle = mele(ouvre, pose_, part(t, 6.1, 6.95) ** 2.2) + secousse(t - 6.95, 15, 5) * 0.09
    else angle = 0
    if (t >= FERME[0] && t < 16) angle = pose_ * (1 - tire) ** 0.8
    if (t >= 20.75) angle = ouvre * ressort(t - 20.75, 6.5, 4.2)
    const plein = t < 16 ? poses : 1 - passe(t, 21.2, 22.4)
    return {
      angle, course: tire,
      bas: mele(mele(0.62, 0.74, plein) - coups * 0.012, 0.31, tasse),
      haut: mele(mele(0.4, 0.46, plein), 0.25, tasse),
      ventre: mele(0.03 + plein * 0.13 + coups * 0.02, 0.035, tasse) + 0.03 * secousse(t - 6.95, 15, 5),
      dome: mele(0.05 + plein * 0.2 * borne(1.6 - angle), 0.05, tasse),
      bosses: plein * (1 - tasse * 0.8),
      plis: tasse,
    }
  }

  function dessineValise(jeu: typeof grande, m: Matrice, toile: Trio, ruban_: Trio, doublure: Trio, logo_: boolean) {
    const coins: [number, number, number, number] = logo_ ? [0.1, A + 0.12, B + 0.12, 0.72] : [0.1, 9, 9, 0]
    const tissu: Matiere = { genre: 1, c: toile, k: ruban_, r: [0.86, 0, 0.25, 0], z: coins, image: marque }
    met(jeu.f.bas, m, tissu)
    met(jeu.f.haut, m, { ...tissu, r: [0.86, 0, 0.25, logo_ ? 0.44 : 0] })
    met(jeu.f.fond, m, { genre: 2, c: doublure, k: [0.62, 0.5, 0.36], r: [0.6, 0, 0.35, 0] })
    met(jeu.f.doublure, m, { genre: 2, c: doublure, k: [0.62, 0.5, 0.36], r: [0.6, 0, 0.35, 0] })
    const gansé: Matiere = logo_ ? CUIR : { genre: 4, c: ruban_, r: [0.5, 0, 0.4, 0] }
    met(jeu.f.lisereBas, m, gansé)
    met(jeu.f.lisereHaut, m, gansé)
    met(jeu.f.dents, m, LAITON)
    met(jeu.f.coutures, m, { genre: 0, c: logo_ ? [0.86, 0.78, 0.6] : [0.5, 0.52, 0.56], r: [0.7, 0, 0.3, 0], ombre: false })
  }

  function curseur(jeu: typeof grande, m: Matrice, course: number, traine: number, couche = 0) {
    const s = mele(DEBUT, FIN, course) + 0.004
    const { p, t, g, n } = jeu.valise.bord(s, false)
    const c = fois(m, base(t, g, n, [p[0] + g[0] * 0.01, p[1] + g[1] * 0.01, p[2] + g[2] * 0.01]), etire(1.3, 1.3, 1.15))
    met(corps, fois(c, pose(0, 0, 0.05)), LAITON)
    met(corps, fois(c, pose(0, 0, -0.05)), LAITON)
    met(pont, fois(c, pose(0, 0, 0.05)), LAITON)
    // La tirette pend, et traîne derrière le mouvement.
    const d = norme([0, 1, 2].map((k) => mele(-m[k * 4 + 1]! + n[k]! * 0.42, t[k]!, couche) - t[k]! * traine) as Trio)
    const y: Trio = [-d[0], -d[1], -d[2]]
    const x = norme(croix(y, n))
    const z = croix(x, y)
    const o = [0, 1, 2].map((k) => p[k]! + n[k]! * 0.13) as Trio
    const q = fois(m, base(x, y, z, o), etire(1.25))
    met(tirette, q, LAITON)
    met(cuir, fois(q, pose(0, -0.4, 0)), { ...CUIR, r: [0.42, 0, 0.5, 0] })
  }

  function scene(t: number) {
    objets = []
    const e = etatValise(t)
    grande.calcule(e)
    // La valise bondit, fait un demi-tour et se pose debout, puis revient à plat.
    const debout = passe(t, 13.05, 13.85) - passe(t, 19.35, 20.1)
    const saut = Math.sin(Math.PI * part(t, 13.0, 13.9)) * 0.75 + Math.sin(Math.PI * part(t, 19.3, 20.15)) * 0.6
    const tasse = 1 - 0.05 * Math.sin(Math.PI * part(t, 12.85, 13.05)) - 0.06 * secousse(t - 13.88, 16, 8) - 0.05 * secousse(t - 20.12, 18, 8)
    const [a, demi] = [(-Math.PI / 2) * debout, (e.bas + e.haut + e.dome * 0.5) / 2]
    const haut = Math.abs(Math.cos(a)) * demi + Math.abs(Math.sin(a)) * (B + 0.03 + PIED) + saut
    const tourne = Math.PI * debout
    const M = fois(pose(mele(0, -0.22, debout), 0, mele(0, -0.1, debout)), etire(2 - tasse, tasse, 2 - tasse), pose(0, haut, 0), tourneY(tourne), tourneX(a), pose(0, -demi, 0))
    const toile = nuit ? lin('#426089') : lin('#213a5c')
    dessineValise(grande, M, toile, nuit ? lin('#2a4263') : lin('#12263f'), lin('#ead9bd'), true)

    // Fichiers
    const serre = e.angle < 1.2 ? borne((e.bas + e.haut * 0.9 + 0.95 * Math.sin(e.angle) - 0.16) / COMBLE) : 1
    if (t < 12.4 || t > 20.7)
      FICHIERS.forEach(([sorte, x, z, sens], k) => {
        const x0 = (t - arrivee(k)) / CHUTE
        const envol = Math.max(0, t - (21.35 + (FICHIERS.length - 1 - k) * 0.095))
        if (x0 < 0 || envol > 0.95) return
        const f = borne(x0)
        const chute = (1 - f * f) * 4.6 + envol * envol * 5.4 + envol * 0.4
        const rebond = 0.05 * Math.abs(secousse(t - arrivee(k) - CHUTE, 14, 9))
        const libre = Math.max(1 - f, borne(envol * 1.4))
        const hasard = Math.sin(k * 12.9898) * 43758.5
        const h = hasard - Math.floor(hasard)
        const y = 0.06 + pile[k]! * serre
        met(F[sorte], fois(M, pose(x * mele(1, 0.75, libre), y + chute + rebond, z), tourneY(sens + (h - 0.5) * 2.2 * libre), tourneX((h - 0.3) * 1.3 * libre + (h - 0.5) * 0.07 * serre), tourneZ((0.5 - h) * 1.7 * libre + (0.5 - h) * 0.06 * serre), etire(1, serre, 1)),
          { genre: 3, c: sorte === 'chemise' ? lin('#dda84a') : [0.94, 0.93, 0.9], image: papiers[sorte], z: [0, 0, 1, 1], r: [sorte === 'mer' || sorte === 'plage' ? 0.18 : 0.75, 0, sorte === 'mer' || sorte === 'plage' ? 1 : 0.4, sorte === 'chemise' ? 40 : 90] })
      })

    // Poignée, étiquette, curseur
    const avant = B + 0.03 + e.ventre * 0.95
    const p = fois(M, pose(0, e.bas * 0.5, avant))
    for (const c of [-1, 1]) {
      met(patte, fois(p, pose(c * 0.46, 0, 0.012)), CUIR)
      met(anneau, fois(p, pose(c * 0.46, 0, 0.06), tourneY(Math.PI / 2)), LAITON)
    }
    met(poignee, fois(p, pose(0, 0, 0.07), tourneX(0.12 * (1 - debout))), { ...CUIR, r: [0.42, 0, 0.5, 1] })
    const L = fois(M, pose(0, e.bas, -B), tourneX(-e.angle), pose(0, 0, B))
    for (const c of [-1, 1]) {
      met(pied, fois(M, pose(c * 1.16, e.bas * 0.55, -B - 0.03 - PIED / 2)), CUIR)
      met(pied, fois(L, pose(c * 1.16, e.haut * 0.6, -B - 0.03 - PIED / 2)), CUIR)
    }
    const balance = debout * (0.34 * secousse(t - 13.6, 7.5, 1.7) - 0.1 * secousse(t - 19.3, 9, 3)) + 0.12 * secousse(t - 12.3, 14, 4)
    const attache = fois(L, pose(-1.02, e.haut + e.dome * 0.35 + 0.035, B - 0.16), tourneX(e.dome * 0.9 + e.bosses * 0.09), tourneY(balance))
    met(patte, fois(attache, pose(0, -0.012, 0.06), tourneX(Math.PI / 2), etire(0.62)), CUIR)
    met(lien, fois(attache, pose(0, 0.02, -0.1)), { ...CUIR, c: [0.36, 0.19, 0.08] })
    met(carte, fois(attache, pose(0, 0.012, -0.63)), { genre: 3, c: [0.95, 0.9, 0.79], image: prix, z: [1, 1, -1, -1], r: [0.6, 0, 0.45, 30] })
    met(oeillet, fois(attache, pose(0, 0.028, -0.235)), LAITON)
    affiche(t < 12.2 ? 0 : t < 21 ? Math.round(38 * passe(t, 12.3, 14.2)) : 0)
    const vite = t > FERME[0] && t < FERME[1] ? 0.55 : t > 20.3 && t < 21.1 ? -0.9 : 0
    curseur(grande, M, e.course, vite * Math.min(1, 6 * Math.min(part(t, FERME[0], FERME[1]), 1 - part(t, FERME[0], FERME[1])) + (t > 16 ? 1 : 0)) + 0.35 * secousse(t - FERME[1], 11, 2.4) + 0.3 * secousse(t - 7.35, 12, 4) * (t < FERME[0] ? 1 : 0), debout)

    // L'archive piégée tombe, s'agite, puis une sangle la ferme.
    const px = 1.62 + 5 * part(t, 18.9, 19.7) ** 2.2
    let creux: [number, number, number, number] = [0, 0, 0, 0]
    if (t > 14.9 && t < 19.7) {
      const f = part(t, 14.95, 15.5)
      const agite = passe(t, 15.7, 15.9) * (1 - passe(t, 16.5, 16.7))
      petite.calcule({ angle: 0.1 * (1 - passe(t, 16.4, 16.7)) + agite * 0.05 * Math.sin(t * 31), course: mele(0.62, 1, passe(t, 16.3, 16.7)), bas: 0.48, haut: 0.42, ventre: 0.06 + agite * 0.05 * Math.sin(t * 27), dome: 0.12 + agite * 0.06 * Math.sin(t * 23 + 1), bosses: 0.8 + agite * 2.2 * Math.sin(t * 19), plis: 0 })
      const m = fois(pose(px, (1 - f * f) * 3.4 + 0.07 * Math.abs(secousse(t - 15.5, 13, 6)) + agite * 0.03 * Math.abs(Math.sin(t * 16)), 1.5), tourneY(-0.12 + agite * 0.05 * Math.sin(t * 21)), tourneZ(0.5 * (1 - f) - 0.1 * passe(t, 18.85, 19.1)), etire(0.54))
      dessineValise(petite, m, nuit ? lin('#7d828d') : lin('#4a505c'), nuit ? lin('#4a4f59') : lin('#2a2f38'), lin('#2b2f38'), false)
      curseur(petite, m, mele(0.62, 1, passe(t, 16.3, 16.7)), 0)
      if (t > 16.55) met(tour, m, { genre: 7, c: [1, 1, 1], r: [0.45, 0, 0.6, 0], image: ruban, z: [5 / TOUR, 0.5, TOUR * passe(t, 16.55, 17.2) + 0.001, 0] })
      creux = [px, 1.5, A * 0.54, B * 0.54]
    }
    return { sol: [mele(0, -0.22, debout), mele(0, -0.1, debout), A, mele(B, demi, debout)], leve: saut, tourne, creux }
  }

  function camera(t: number, format: number) {
    const az = suit(t, [[0, -0.34], [5.6, -0.4], [7.6, -0.56], [12.2, 0.5], [14, 0.52], [19, 0.44], [21.4, -0.3], [24, -0.34]])
    const haut = suit(t, [[0, 0.56], [6.2, 0.52], [8.6, 0.44], [12, 0.5], [14, 0.2], [19, 0.22], [20.6, 0.54], [24, 0.56]])
    const loin = suit(t, [[0, 11.3], [5.6, 11.2], [7.8, 9.6], [9.8, 9], [12.4, 9], [14, 10.3], [19, 10.2], [20.6, 11], [24, 11.3]])
    const vise = suit(t, [[0, 1.18], [5.6, 1.24], [8.2, 0.62], [12.4, 0.5], [14, 1.12], [19, 1.08], [20.8, 1.2], [24, 1.18]])
    const cote = suit(t, [[0, -0.05], [12.8, 0], [15, 0.26], [19, 0.3], [21, -0.05], [24, -0.05]])
    const cible: Trio = [cote, vise, 0]
    const oeil: Trio = [cible[0] + Math.sin(az) * Math.cos(haut) * loin, cible[1] + Math.sin(haut) * loin, Math.cos(az) * Math.cos(haut) * loin]
    return { oeil, vue: fois(optique(2 * Math.atan(Math.tan(0.23) * Math.max(1, CADRE / format)), format, 2, 30), regarde(oeil, cible)) }
  }

  const instances = (p: Objet) => {
    gl.bindVertexArray(p.f.v)
    if (p.f.combien) gl.drawElementsInstanced(gl.TRIANGLES, p.f.n, gl.UNSIGNED_SHORT, 0, p.f.combien)
    else {
      gl.vertexAttrib4f(4, 1, 0, 0, 0)
      gl.vertexAttrib4f(5, 0, 1, 0, 0)
      gl.vertexAttrib4f(6, 0, 0, 1, 0)
      gl.drawElements(gl.TRIANGLES, p.f.n, gl.UNSIGNED_SHORT, 0)
    }
  }

  return {
    nuit(oui: boolean) {
      nuit = oui
    },
    dessine(t: number) {
      const { sol, leve, tourne, creux } = scene(t)
      const [l, h] = [gl.drawingBufferWidth, gl.drawingBufferHeight]
      const { oeil, vue } = camera(t, l / h)
      gl.enable(gl.DEPTH_TEST)
      gl.disable(gl.BLEND)
      gl.disable(gl.CULL_FACE)
      // Ombres
      gl.bindTexture(gl.TEXTURE_2D, null)
      gl.bindFramebuffer(gl.FRAMEBUFFER, cadreOmbre)
      gl.viewport(0, 0, COTE, COTE)
      gl.clear(gl.DEPTH_BUFFER_BIT)
      gl.useProgram(P.portee)
      gl.uniformMatrix4fv(u(P.portee, 'uL'), false, PROJECTEUR)
      for (const o of objets) if (o.ombre !== false && o.genre !== 7) {
        gl.uniformMatrix4fv(u(P.portee, 'uM'), false, o.m)
        instances(o)
      }
      // Image
      gl.bindFramebuffer(gl.FRAMEBUFFER, null)
      gl.viewport(0, 0, l, h)
      gl.clearColor(0, 0, 0, 0)
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
      const commun = (p: WebGLProgram) => {
        gl.useProgram(p)
        gl.uniformMatrix4fv(u(p, 'uV'), false, vue)
        gl.uniformMatrix4fv(u(p, 'uL'), false, PROJECTEUR)
        gl.uniform1f(u(p, 'uNuit'), nuit ? 1 : 0)
        gl.uniform1i(u(p, 'uOmb'), 1)
        gl.uniform1i(u(p, 'uCre'), 2)
      }
      gl.activeTexture(gl.TEXTURE1)
      gl.bindTexture(gl.TEXTURE_2D, carteOmbre)
      gl.bindSampler(1, compare)
      gl.activeTexture(gl.TEXTURE2)
      gl.bindTexture(gl.TEXTURE_2D, carteOmbre)
      gl.activeTexture(gl.TEXTURE0)
      commun(P.sol)
      gl.uniform2f(u(P.sol, 'uTaille'), l, h)
      gl.uniform4fv(u(P.sol, 'uB'), sol)
      gl.uniform4f(u(P.sol, 'uC'), leve, tourne, 0.3, -0.12)
      gl.uniform4fv(u(P.sol, 'uD'), creux)
      gl.depthMask(false)
      gl.bindVertexArray(plan.v)
      gl.drawElements(gl.TRIANGLES, plan.n, gl.UNSIGNED_SHORT, 0)
      gl.depthMask(true)
      const p = P.objet
      commun(p)
      gl.uniform3fv(u(p, 'uOeil'), oeil)
      gl.uniform3fv(u(p, 'uCle'), CLE)
      gl.uniform1i(u(p, 'uTex'), 0)
      for (const o of objets) {
        gl.uniformMatrix4fv(u(p, 'uM'), false, o.m)
        gl.uniform1i(u(p, 'uG'), o.genre)
        gl.uniform4f(u(p, 'uC'), ...(o.c ?? [1, 1, 1]), 1)
        gl.uniform4f(u(p, 'uK'), ...(o.k ?? [0, 0, 0]), 1)
        gl.uniform4f(u(p, 'uR'), ...(o.r ?? [0.5, 0, 1, 0]))
        gl.uniform4f(u(p, 'uZ'), ...(o.z ?? [0, 0, 1, 1]))
        gl.bindTexture(gl.TEXTURE_2D, o.image ?? marque)
        instances(o)
      }
      gl.bindVertexArray(null)
      gl.bindSampler(1, null)
    },
  }
}
export type Film = Awaited<ReturnType<typeof creeFilm>>
