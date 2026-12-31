// Héros de l'accueil : calculs communs de la valise (vecteurs, matrices, mouvements, formes simples).

export type Trio = [number, number, number]
export type Matrice = Float32Array

export const borne = (v: number, min = 0, max = 1) => Math.min(max, Math.max(min, v))
export const mele = (a: number, b: number, k: number) => a + (b - a) * k
export const doux = (k: number) => k * k * (3 - 2 * k)
export const part = (t: number, a: number, b: number) => borne((t - a) / (b - a))
export const passe = (t: number, a: number, b: number) => doux(part(t, a, b))
/** Rejoint 1 en le dépassant un peu, puis se calme. */
export const ressort = (x: number, vif = 9, frein = 5) => (x <= 0 ? 0 : 1 - Math.exp(-frein * x) * Math.cos(vif * x))
/** Secousse d'amplitude 1 qui s'éteint. */
export const secousse = (x: number, vif = 24, frein = 7) => (x <= 0 ? 0 : Math.exp(-frein * x) * Math.sin(vif * x))
/** Valeur à l'instant `t` entre des repères [instant, valeur], avec départs et arrivées en douceur. */
export const suit = (t: number, reperes: [number, number][]) => {
  let i = 1
  while (i < reperes.length - 1 && t > reperes[i]![0]) i++
  const [a, x] = reperes[i - 1]!
  const [b, y] = reperes[i]!
  return mele(x, y, passe(t, a, b))
}

export const moins = (a: Trio, b: Trio): Trio => [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
export const croix = (a: Trio, b: Trio): Trio => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
export const scal = (a: Trio, b: Trio) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
export const norme = (v: Trio): Trio => {
  const l = Math.sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) || 1
  return [v[0] / l, v[1] / l, v[2] / l]
}

/* Matrices 4 × 4, rangées par colonnes comme les attend la carte graphique. */
export const base = (x: Trio, y: Trio, z: Trio, o: Trio): Matrice => new Float32Array([...x, 0, ...y, 0, ...z, 0, ...o, 1])
export const pose = (x: number, y: number, z: number) => base([1, 0, 0], [0, 1, 0], [0, 0, 1], [x, y, z])
export const etire = (x: number, y = x, z = x) => base([x, 0, 0], [0, y, 0], [0, 0, z], [0, 0, 0])
export const tourneX = (a: number) => base([1, 0, 0], [0, Math.cos(a), Math.sin(a)], [0, -Math.sin(a), Math.cos(a)], [0, 0, 0])
export const tourneY = (a: number) => base([Math.cos(a), 0, -Math.sin(a)], [0, 1, 0], [Math.sin(a), 0, Math.cos(a)], [0, 0, 0])
export const tourneZ = (a: number) => base([Math.cos(a), Math.sin(a), 0], [-Math.sin(a), Math.cos(a), 0], [0, 0, 1], [0, 0, 0])
export const fois = (...m: Matrice[]): Matrice => m.reduce((a, b) => {
  const r = new Float32Array(16)
  for (let c = 0; c < 4; c++) for (let l = 0; l < 4; l++) for (let k = 0; k < 4; k++) r[c * 4 + l]! += a[k * 4 + l]! * b[c * 4 + k]!
  return r
})
export const place = (m: Matrice, [x, y, z]: Trio): Trio => [0, 1, 2].map((l) => m[l]! * x + m[4 + l]! * y + m[8 + l]! * z + m[12 + l]!) as Trio
export const regarde = (oeil: Trio, cible: Trio): Matrice => {
  const z = norme(moins(oeil, cible))
  const x = norme(croix([0, 1, 0], z))
  const y = croix(z, x)
  return new Float32Array([x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -scal(x, oeil), -scal(y, oeil), -scal(z, oeil), 1])
}
export const optique = (angle: number, format: number, pres: number, loin: number): Matrice => {
  const f = 1 / Math.tan(angle / 2)
  return new Float32Array([f / format, 0, 0, 0, 0, f, 0, 0, 0, 0, (loin + pres) / (pres - loin), -1, 0, 0, (2 * loin * pres) / (pres - loin), 0])
}

/* ── Formes. Un sommet : place, normale, tissu et plan (4), ombre douce et distance au bord (2). ── */
export const PAS = 12
export interface Forme {
  s: Float32Array
  i: Uint16Array
}

/** Faces d'une grille de `n` colonnes et `m` rangées, refermée sur elle-même au besoin. */
export const trame = (n: number, m: number, tour = false, boucle = false) => {
  const i: number[] = []
  for (let r = 0; r < (boucle ? m : m - 1); r++)
    for (let c = 0; c < (tour ? n : n - 1); c++) {
      const a = r * n + c
      const b = r * n + ((c + 1) % n)
      const h = ((r + 1) % m) * n
      i.push(a, b, h + c, b, h + ((c + 1) % n), h + c)
    }
  return new Uint16Array(i)
}

/** Normales d'une grille, d'après ses voisines. `sens` vaut -1 pour les retourner. */
export function normales(s: Float32Array, n: number, m: number, sens = 1, tour = false, boucle = false) {
  for (let r = 0; r < m; r++) {
    const h = boucle ? (r + 1) % m : Math.min(m - 1, r + 1)
    const b = boucle ? (r + m - 1) % m : Math.max(0, r - 1)
    for (let c = 0; c < n; c++) {
      const d = tour ? (c + 1) % n : Math.min(n - 1, c + 1)
      const g = tour ? (c + n - 1) % n : Math.max(0, c - 1)
      const [p, q, u, v] = [(r * n + d) * PAS, (r * n + g) * PAS, (h * n + c) * PAS, (b * n + c) * PAS]
      const ax = s[p]! - s[q]!, ay = s[p + 1]! - s[q + 1]!, az = s[p + 2]! - s[q + 2]!
      const bx = s[u]! - s[v]!, by = s[u + 1]! - s[v + 1]!, bz = s[u + 2]! - s[v + 2]!
      const x = ay * bz - az * by, y = az * bx - ax * bz, z = ax * by - ay * bx
      const l = (Math.sqrt(x * x + y * y + z * z) || 1) * sens
      const k = (r * n + c) * PAS
      s[k + 3] = x / l
      s[k + 4] = y / l
      s[k + 5] = z / l
    }
  }
}

/** Boîte aux arêtes arrondies. `fin` : points par arrondi, deux pour les grandes pièces, un ou zéro pour les petites. */
export function boite(x: number, y: number, z: number, r: number, courbe = (_x: number, _z: number) => 0, fin = 2): Forme {
  const s: number[] = []
  const i: number[] = []
  const demi = [x, y, z]
  const crans = (h: number) => [-h, ...(fin > 1 ? [-h + r * 0.4] : []), ...(fin ? [-h + r, h - r] : []), ...(fin > 1 ? [h - r * 0.4] : []), h].flatMap((c, k, t) => (fin > 1 && k === t.length / 2 ? [0, c] : [c]))
  const n = [2, 4, 7][fin]!
  for (let axe = 0; axe < 3; axe++)
    for (const cote of [-1, 1]) {
      const [u, v] = [(axe + 1) % 3, (axe + 2) % 3]
      const debut = s.length / PAS
      const cu = crans(demi[u]!)
      const cv = crans(demi[v]!)
      for (const b of cv)
        for (const a of cu) {
          const p = [0, 0, 0]
          p[axe] = cote * demi[axe]!
          p[u] = a
          p[v] = b
          const coeur = p.map((w, k) => borne(w, r - demi[k]!, demi[k]! - r))
          const normale = norme(p.map((w, k) => w - coeur[k]!) as Trio)
          const q = coeur.map((w, k) => w + normale[k]! * r)
          s.push(q[0]!, q[1]! + courbe(q[0]!, q[2]!), q[2]!, ...normale, q[0]! / x, q[2]! / z, q[0]!, q[2]!, 1, q[1]! / y)
        }
      for (let b = 0; b < n - 1; b++)
        for (let a = 0; a < n - 1; a++) {
          const k = debut + b * n + a
          if (cote > 0) i.push(k, k + 1, k + n, k + 1, k + n + 1, k + n)
          else i.push(k, k + n, k + 1, k + 1, k + n, k + n + 1)
        }
    }
  return { s: new Float32Array(s), i: new Uint16Array(i) }
}

/** Plaque découpée, chanfreinée, avec ou sans trou. Contours en coordonnées (x, y), épaisseur sur z. */
export function plaque(dehors: [number, number][], dedans: [number, number][] | null, e: number, b: number): Forme {
  const n = dehors.length
  const centre = dehors.reduce((a, p) => [a[0] + p[0] / n, a[1] + p[1] / n], [0, 0])
  const trou = dedans ?? dehors.map(() => centre as [number, number])
  const s: number[] = []
  // Coupe : du trou vers le bord sur le dessus, puis retour par le dessous.
  const vers = (k: number, z: number, d: number) => {
    for (let j = 0; j < n; j++) {
      const [a, c] = [trou[j]!, dehors[j]!]
      const l = Math.hypot(c[0] - a[0], c[1] - a[1]) || 1
      const f = k + d / l
      const x = mele(a[0], c[0], f)
      const y = mele(a[1], c[1], f)
      s.push(x, y, z, 0, 0, 1, x, y, x, y, 1, z / e)
    }
  }
  const h = dedans ? b : 0
  const coupe: [number, number, number][] = [[0, e, h], [0, e, h * 1.4 + 0.001], [1, e, -b * 1.4], [1, e, -b], [1, e - b, 0], [1, b - e, 0], [1, -e, -b], [1, -e, -b * 1.4], [0, -e, h * 1.4 + 0.001], [0, -e, h], ...(dedans ? ([[0, b - e, 0], [0, e - b, 0]] as [number, number, number][]) : [])]
  coupe.forEach(([k, z, d]) => vers(k, z, d))
  const f = new Float32Array(s)
  normales(f, n, coupe.length, 1, true, Boolean(dedans))
  return { s: f, i: trame(n, coupe.length, true, Boolean(dedans)) }
}

/** Arrondit un tracé fermé en y taillant les coins, puis le découpe en `n` points réguliers. */
export function arrondi(points: [number, number][], n: number, tours = 3): [number, number][] {
  let p = points
  for (let t = 0; t < tours; t++) p = p.flatMap((a, k) => { const b = p[(k + 1) % p.length]!; return [[mele(a[0], b[0], 0.25), mele(a[1], b[1], 0.25)], [mele(a[0], b[0], 0.75), mele(a[1], b[1], 0.75)]] as [number, number][] })
  const longs = p.map((a, k) => Math.hypot(p[(k + 1) % p.length]![0] - a[0], p[(k + 1) % p.length]![1] - a[1]))
  const total = longs.reduce((a, b) => a + b, 0)
  const r: [number, number][] = []
  let k = 0
  let fait = 0
  for (let j = 0; j < n; j++) {
    const but = (j / n) * total
    while (fait + longs[k]! < but) fait += longs[k++]!
    const f = (but - fait) / longs[k]!
    const [a, b] = [p[k]!, p[(k + 1) % p.length]!]
    r.push([mele(a[0], b[0], f), mele(a[1], b[1], f)])
  }
  return r
}

/** Tube le long d'un chemin. `ecrase` aplatit la section. */
export function tube(chemin: Trio[], rayon: (k: number) => number, cotes = 10, ferme = false, haut: Trio = [0, 1, 0], ecrase = 1): Forme {
  const n = chemin.length
  const s = new Float32Array(n * cotes * PAS)
  gaine(s, chemin, rayon, cotes, ferme, haut, ecrase)
  return { s, i: trame(cotes, n, true, ferme) }
}
export function gaine(s: Float32Array, chemin: Trio[], rayon: (k: number) => number, cotes: number, ferme: boolean, haut: Trio, ecrase = 1) {
  const n = chemin.length
  let long = 0
  for (let j = 0; j < n; j++) {
    const a = chemin[ferme ? (j + n - 1) % n : Math.max(0, j - 1)]!
    const b = chemin[ferme ? (j + 1) % n : Math.min(n - 1, j + 1)]!
    const p = chemin[j]!
    if (j) long += Math.hypot(...moins(p, chemin[j - 1]!))
    const d = norme(moins(b, a))
    const x = norme(croix(haut, d))
    const y = croix(d, x)
    const r = rayon(j / (n - 1))
    for (let c = 0; c < cotes; c++) {
      const u = (c / cotes) * 2 * Math.PI
      const [f, g] = [Math.cos(u), Math.sin(u) * ecrase]
      const q = (j * cotes + c) * PAS
      const m = norme([x[0] * f * ecrase + (y[0] * g) / ecrase, x[1] * f * ecrase + (y[1] * g) / ecrase, x[2] * f * ecrase + (y[2] * g) / ecrase])
      for (let k = 0; k < 3; k++) {
        s[q + k] = p[k]! + (x[k]! * f + y[k]! * g) * r
        s[q + 3 + k] = m[k]!
      }
      s[q + 6] = long
      s[q + 7] = (c / cotes) * r * 6.28
      s[q + 8] = long
      s[q + 9] = Math.sin(u)
      s[q + 10] = 1
      s[q + 11] = f
    }
  }
}
