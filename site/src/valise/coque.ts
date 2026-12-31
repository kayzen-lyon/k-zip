// Héros de l'accueil : la valise souple. Deux coques cousues sur le même tour, une fermeture entre les deux.
// Tout est recalculé à chaque image : le tissu gonfle, se tasse, et le curseur rapproche les deux bords.
import { PAS, borne, croix, doux, gaine, mele, moins, normales, norme, trame, type Trio } from './calcul.ts'

/** Demi-largeur, demi-profondeur et arrondi des coins. */
export const A = 1.72
export const B = 1.16
const R = 0.52
/** Points du tour, dents de chaque côté, points de couture de chaque côté. */
const N = 176
export const DENTS = 116
export const POINTS = 150
/** La fermeture part du dos à gauche, passe devant et finit au dos à droite (part du tour). */
export const DEBUT = 0.085
export const FIN = 0.915

export interface Etat {
  /** Angle du couvercle, en radians. */
  angle: number
  /** Course du curseur, de 0 (ouvert) à 1 (fermé). */
  course: number
  /** Hauteur des flancs du bas et du couvercle. */
  bas: number
  haut: number
  /** Tissu poussé par le contenu : flancs, dessus, bosses. */
  ventre: number
  dome: number
  bosses: number
  /** Plis d'accordéon quand la valise se tasse. */
  plis: number
}

/* Le tour : un rectangle arrondi, parcouru à vitesse constante depuis le milieu du dos, par la gauche. */
const droitX = A - R
const droitZ = B - R
const quart = (Math.PI / 2) * R
export const TOUR = 4 * (droitX + droitZ) + 4 * quart
const tour = (s: number): [number, number, number, number] => {
  let l = (((s % 1) + 1) % 1) * TOUR
  const pans: [number, (l: number) => [number, number, number, number]][] = [
    [droitX, (d) => [-d, -B, 0, -1]],
    [quart, (d) => { const a = d / R; return [-droitX - R * Math.sin(a), -droitZ - R * Math.cos(a), -Math.sin(a), -Math.cos(a)] }],
    [2 * droitZ, (d) => [-A, -droitZ + d, -1, 0]],
    [quart, (d) => { const a = d / R; return [-droitX - R * Math.cos(a), droitZ + R * Math.sin(a), -Math.cos(a), Math.sin(a)] }],
    [2 * droitX, (d) => [-droitX + d, B, 0, 1]],
    [quart, (d) => { const a = d / R; return [droitX + R * Math.sin(a), droitZ + R * Math.cos(a), Math.sin(a), Math.cos(a)] }],
    [2 * droitZ, (d) => [A, droitZ - d, 1, 0]],
    [quart, (d) => { const a = d / R; return [droitX + R * Math.cos(a), -droitZ - R * Math.sin(a), Math.cos(a), -Math.sin(a)] }],
    [droitX, (d) => [droitX - d, -B, 0, -1]],
  ]
  for (const [long, ou] of pans) {
    if (l <= long) return ou(l)
    l -= long
  }
  return [0, -B, 0, -1]
}
const CONTOUR = Array.from({ length: N + 1 }, (_, i) => tour(i / N))

/* Rangées d'une coque, du bord vers le centre : hauteur, retrait, échelle, distance au bord, côté dessus. */
const FLANC = 7
const COIN = 4
const DESSUS = 9
const DEHORS = 3 + FLANC + COIN + 1 + DESSUS
const DEDANS = 2 + 5 + 1 + 8
const LISERE = 3 + FLANC

const nouvelle = (m: number) => ({ s: new Float32Array((N + 1) * m * PAS), i: trame(N + 1, m), n: N + 1, m, sens: 0 })
export type Nappe = ReturnType<typeof nouvelle>

export function creeValise() {
  const nappes = { bas: nouvelle(DEHORS), haut: nouvelle(DEHORS), fond: nouvelle(DEDANS), doublure: nouvelle(DEDANS) }
  const lisereS = () => ({ s: new Float32Array(N * 8 * PAS), i: trame(8, N, true, true) })
  const liseres = { bas: lisereS(), haut: lisereS() }
  const dents = new Float32Array(DENTS * 2 * 12)
  const coutures = new Float32Array(POINTS * 4 * 12)
  let e: Etat
  const ecarts: Trio[] = CONTOUR.map(() => [0, 0, 0])

  const mou = (nx: number, nz: number) => 1 - Math.min(1, 6 * nx * nx * nz * nz * 4)
  /** Fait basculer un point du couvercle autour de la charnière, au dos. */
  const bascule = ([x, y, z]: Trio): Trio => {
    const [c, s] = [Math.cos(e.angle), Math.sin(e.angle)]
    return [x, e.bas + y * c + (z + B) * s, -B - y * s + (z + B) * c]
  }

  /** Une rangée : hauteur `h`, recul vers le dehors `o`, échelle du plan `r`, influence de la fermeture `f`. */
  function rangee(nappe: Nappe, k: number, dessus: boolean, h: number, o: number, r: number, f: number, bande: number, plat: boolean, ombre: number, dedans: boolean) {
    const s = nappe.s
    for (let i = 0; i <= N; i++) {
      const [x, z, nx, nz] = CONTOUR[i]!
      const px = (x + nx * Math.min(o, 0)) * r
      const pz = (z + nz * Math.min(o, 0)) * r
      let y = h
      if (r < 1 && !dedans) y += e.bosses * (Math.sin(px * 3.1 + 1) * Math.sin(pz * 4.3 + 0.6) + 0.6 * Math.sin(px * 5.7 + pz * 3.3)) * (1 - r * r) * 0.05
      const affaisse = dessus ? 0 : -mou(nx, nz) * 0.035 * borne(e.angle * 2) * borne(1 - bande * 3)
      let p: Trio = [(x + nx * o) * r, y, (z + nz * o) * r]
      if (dessus) {
        p = bascule(p)
        const d = ecarts[i]!
        p = [p[0] + d[0] * f, p[1] + d[1] * f, p[2] + d[2] * f]
      } else p = [p[0], e.bas - y + affaisse, p[2]]
      const q = (k * (N + 1) + i) * PAS
      s[q] = p[0]
      s[q + 1] = p[1]
      s[q + 2] = p[2]
      s[q + 6] = plat ? px : (i / N) * TOUR
      s[q + 7] = plat ? pz : bande
      s[q + 8] = px
      s[q + 9] = pz
      s[q + 10] = ombre
      s[q + 11] = plat ? 9 : bande
    }
  }

  function coque(nappe: Nappe, dessus: boolean) {
    const H = dessus ? e.haut : e.bas
    const ruban = Math.min(0.1, H * 0.36)
    const coin = Math.min(0.13, H * 0.36)
    const dome = dessus ? e.dome : 0
    let k = 0
    const pose = (h: number, o: number, r: number, f: number, bande: number, plat = false, ombre = 1) => rangee(nappe, k++, dessus, h, o, r, f, bande, plat, ombre, false)
    pose(0, 0, 1, 1, 0)
    pose(ruban * 0.96, 0.012, 1, 1, ruban * 0.96)
    pose(ruban, 0.03, 1, 1, ruban)
    for (let j = 1; j <= FLANC; j++) {
      const a = j / FLANC
      const h = mele(ruban, H - coin, a)
      const o = 0.03 + e.ventre * Math.sin(Math.PI * borne(h / H) * 0.92) + e.plis * Math.sin(a * Math.PI * 4) * 0.026
      pose(h, o, 1, 1 - a * 0.25, h, false, dessus ? 1 : mele(1, 0.72, a))
    }
    for (let j = 1; j <= COIN; j++) {
      const a = (j / COIN) * (Math.PI / 2)
      pose(H - coin + Math.sin(a) * coin, 0.03 - (1 - Math.cos(a)) * coin, 1, 0.75, H - coin + a * coin, false, dessus ? 1 : 0.6)
    }
    // Même place, autre sens du tissu : le liseré cache le raccord.
    pose(H, 0.03 - coin, 1, 0.75, 9, true, dessus ? 1 : 0.6)
    for (let j = 1; j <= DESSUS; j++) {
      const r = 1 - (j / DESSUS) ** 0.85
      const f = Math.max(r, 0.0001)
      pose(H + dome * (1 - r ** 2.4), 0.03 - coin, f, 0.75 * r ** 1.6, 9, true, dessus ? 1 : 0.5)
    }
    finit(nappe, LISERE - 3)
  }

  function interieur(nappe: Nappe, dessus: boolean) {
    const H = (dessus ? e.haut : e.bas) - 0.07
    const dome = dessus ? e.dome - e.bosses * 0.07 : 0
    let k = 0
    const sombre = (a: number) => mele(1, dessus ? 0.8 : 0.5, a)
    const pose = (h: number, o: number, r: number, f: number, bande: number, plat = false, ombre = 1) => rangee(nappe, k++, dessus, h, o, r, f, bande, plat, ombre, true)
    pose(0, 0, 1, 1, 0)
    pose(0.02, -0.035, 1, 1, 0.02)
    for (let j = 1; j <= 5; j++) {
      const a = j / 5
      pose(mele(0.02, H, a), -0.045 + e.ventre * Math.sin(Math.PI * a) * 0.9 - 0.05 * a ** 4, 1, 1 - a * 0.25, a * H, false, sombre(a))
    }
    pose(H, -0.095, 1, 0.75, 9, true, sombre(1))
    for (let j = 1; j <= 8; j++) {
      const r = Math.max(1 - j / 8, 0.0001)
      pose(H + dome * (1 - r * r), -0.095, r, 0.75 * r ** 1.6, 9, true, sombre(1 - 0.5 * (1 - r)))
    }
    finit(nappe, 3, -1)
  }

  /** Normales, tournées vers le dehors : le sens de la grille est vérifié une fois sur le devant. */
  function finit(nappe: Nappe, temoin: number, vers = 1) {
    normales(nappe.s, nappe.n, nappe.m, nappe.sens || 1)
    // Le tour se referme : même normale au premier et au dernier point.
    for (let r = 0; r < nappe.m; r++) for (let c = 3; c < 6; c++) {
      const [a, b] = [r * nappe.n * PAS + c, (r * nappe.n + N) * PAS + c]
      nappe.s[a] = nappe.s[b] = (nappe.s[a]! + nappe.s[b]!) / 2
    }
    if (nappe.sens) return
    const q = (temoin * nappe.n + (N >> 1)) * PAS
    const devant = nappe.s[q + 5]! * Math.cos(nappe === nappes.haut || nappe === nappes.doublure ? e.angle : 0) + nappe.s[q + 4]! * Math.sin(nappe === nappes.haut || nappe === nappes.doublure ? e.angle : 0)
    nappe.sens = devant * vers > 0 ? 1 : -1
    if (nappe.sens < 0) finit(nappe, temoin, vers)
  }

  /** Lit une rangée d'une coque à la part `s` du tour : place, sens du tour, dehors. */
  function lit(nappe: Nappe, k: number, s: number): [Trio, Trio, Trio] {
    const f = s * N
    const i = Math.min(N - 1, Math.floor(f))
    const [a, b] = [(k * nappe.n + i) * PAS, (k * nappe.n + i + 1) * PAS]
    const v = nappe.s
    const p = [0, 1, 2].map((c) => mele(v[a + c]!, v[b + c]!, f - i)) as Trio
    const t = norme([v[b]! - v[a]!, v[b + 1]! - v[a + 1]!, v[b + 2]! - v[a + 2]!])
    const n = norme([3, 4, 5].map((c) => mele(v[a + c]!, v[b + c]!, f - i)) as Trio)
    return [p, t, n]
  }
  const ecrit = (cible: Float32Array, k: number, x: Trio, y: Trio, z: Trio, o: Trio) => {
    // Trois rangées de la matrice : la carte graphique les lit telles quelles.
    for (let l = 0; l < 3; l++) cible.set([x[l]!, y[l]!, z[l]!, o[l]!], k * 12 + l * 4)
  }

  function lisere(cible: { s: Float32Array }, nappe: Nappe) {
    const chemin: Trio[] = []
    const k = LISERE + 1
    for (let i = 0; i < N; i++) {
      const q = (k * nappe.n + i) * PAS
      const v = nappe.s
      chemin.push([v[q]! + v[q + 3]! * 0.008, v[q + 1]! + v[q + 4]! * 0.008, v[q + 2]! + v[q + 5]! * 0.008])
    }
    gaine(cible.s, chemin, () => 0.03, 8, true, [0.01, 1, 0.02])
  }

  return {
    nappes, liseres, dents, coutures, lit,
    /** Bord du bas, bord du couvercle et sens vers l'autre bord. */
    bord(s: number, dessus: boolean): { p: Trio; t: Trio; g: Trio; n: Trio } {
      const nappe = dessus ? nappes.haut : nappes.bas
      const [p, t] = lit(nappe, 0, s)
      const [q] = lit(nappe, 1, s)
      const g = norme(moins(p, q))
      return { p, t, g, n: norme(croix(t, g)) }
    },
    calcule(etat: Etat) {
      e = etat
      const bout = mele(DEBUT, FIN, e.course)
      const calme = borne(1 - e.angle / 0.55)
      const large = mele(0.012, 0.17, calme)
      for (let i = 0; i <= N; i++) {
        const [x, z, nx, nz] = CONTOUR[i]!
        const s = i / N
        const avant = 1 - doux(borne((s - bout) / large))
        const apres = 1 - doux(borne((FIN + 0.015 - s) / (large * 0.3)))
        const k = Math.max(avant, apres)
        const [a, b, c] = bascule([x, 0, z])
        ecarts[i] = [(x - a) * k, (e.bas - mou(nx, nz) * 0.035 * borne(e.angle * 2) - b) * k, (z - c) * k]
      }
      coque(nappes.bas, false)
      coque(nappes.haut, true)
      interieur(nappes.fond, false)
      interieur(nappes.doublure, true)
      lisere(liseres.bas, nappes.bas)
      lisere(liseres.haut, nappes.haut)
      const pas = (FIN - DEBUT) / DENTS
      for (let j = 0; j < DENTS * 2; j++) {
        const dessus = j >= DENTS
        const s = DEBUT + ((j % DENTS) + (dessus ? 0.75 : 0.25)) * pas
        const { p, t, g, n } = this.bord(s, dessus)
        ecrit(dents, j, t, g, n, [p[0] + g[0] * 0.012, p[1] + g[1] * 0.012, p[2] + g[2] * 0.012])
      }
      for (let j = 0; j < POINTS * 4; j++) {
        const nappe = j < POINTS * 2 ? nappes.bas : nappes.haut
        const ligne = Math.floor(j / POINTS) % 2
        const [p, t, n] = lit(nappe, ligne ? 1 : 3, ((j % POINTS) + 0.5) / POINTS)
        const g = croix(n, t)
        ecrit(coutures, j, t, n, g, [p[0] + n[0] * 0.004, p[1] + n[1] * 0.004, p[2] + n[2] * 0.004])
      }
    },
  }
}
export type Valise = ReturnType<typeof creeValise>
