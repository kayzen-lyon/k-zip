// Héros de l'accueil : programmes de la carte graphique (matières, lumières, ombres).

export type Nuanceur = [sommets: string, pixels: string]

const ENTREES = `
layout(location=0) in vec3 aP; layout(location=1) in vec3 aN; layout(location=2) in vec4 aT; layout(location=3) in vec2 aO;
layout(location=4) in vec4 aX; layout(location=5) in vec4 aY; layout(location=6) in vec4 aZ;
uniform mat4 uM;
vec4 monde(){ vec4 p = vec4(aP, 1.); return uM * vec4(dot(aX, p), dot(aY, p), dot(aZ, p), 1.); }`

/** Ombre portée, plus large quand l'obstacle est loin. */
const OMBRE = `
uniform highp sampler2DShadow uOmb; uniform highp sampler2D uCre;
const vec2 D[12] = vec2[](vec2(-.33,-.94),vec2(-.7,-.35),vec2(-.94,.28),vec2(-.42,.62),vec2(.1,.96),vec2(.6,.72),vec2(.95,.1),vec2(.7,-.52),vec2(.18,-.62),vec2(-.2,-.12),vec2(.32,.2),vec2(-.1,.3));
float ombre(vec4 s4, float biais, float large){
  vec3 s = s4.xyz * .5 + .5; if (max(abs(s4.x), abs(s4.y)) > .99) return 1.;
  float t = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(.06711056, .00583715)))) * 6.283; mat2 r = mat2(cos(t), sin(t), -sin(t), cos(t));
  float d = 0., n = 0.; for (int i = 0; i < 12; i++) { float z = texture(uCre, s.xy + r * D[i] * .02 * large).r; if (z < s.z - biais) { d += z; n++; } }
  if (n < .5) return 1.; float e = clamp((s.z - d / n) * 2.6, .06, 1.) * .024 * large + .0011;
  float a = 0.; for (int i = 0; i < 12; i++) a += texture(uOmb, vec3(s.xy + r * D[i] * e, s.z - biais)); return a / 12.;
}`

export const PORTEE: Nuanceur = [`${ENTREES} uniform mat4 uL; void main(){ gl_Position = uL * monde(); }`, 'void main(){}']

/* Le sol n'existe que par ses ombres ; la nuit, un halo l'éclaire. */
export const SOL: Nuanceur = [
  'layout(location=0) in vec3 aP; uniform mat4 uV, uL; out vec3 vP; out vec4 vS; void main(){ vP = vec3(aP.x * 9., 0., aP.z * 9.); vS = uL * vec4(vP, 1.); gl_Position = uV * vec4(vP, 1.); }',
  `in vec3 vP; in vec4 vS; out vec4 sortie; uniform vec4 uB, uC, uD; uniform float uNuit; uniform vec2 uTaille; ${OMBRE}
float creux(vec4 b, vec4 c){ float a = c.y; vec2 p = mat2(cos(a), -sin(a), sin(a), cos(a)) * (vP.xz - b.xy); vec2 q = abs(p) - b.zw + c.z; float d = length(max(q, 0.)) + min(max(q.x, q.y), 0.) - c.z; float h = .16 + c.x * 1.4; return exp(-max(d, 0.) / h) * mix(1., .8, smoothstep(0., -.3, d)) * exp(-c.x * 7.); }
void main(){
  float o = 1. - ombre(vS, .0016, 1.7), a = o * .3 * smoothstep(5.2, 2.6, length(vP.xz)) + creux(uB, uC) * .42 + creux(uD, vec4(0., uC.w, .1, 0.)) * .34 * step(.01, uD.z);
  float halo = uNuit * smoothstep(1., 0., length(vP.xz * vec2(.21, .3) - vec2(0., .06))); halo = halo * halo + (fract(52.98 * fract(dot(gl_FragCoord.xy, vec2(.0671, .00584)))) - .5) * .02 * step(.004, halo);
  vec3 c = mix(vec3(.05, .105, .2), vec3(.0), uNuit); a = min(a, .8);
  vec3 l = vec3(.13, .23, .4) * halo; float al = halo * .8;
  // Le sol s'efface avant les bords de la toile, à gauche et en bas.
  vec2 b = smoothstep(vec2(0.), vec2(.1, .07), gl_FragCoord.xy / uTaille);
  sortie = (uNuit > .5 ? vec4(l * (1. - a), max(al, a * .7)) : vec4(c * a, a)) * b.x * b.y;
}`,
]

export const OBJET: Nuanceur = [
  `${ENTREES} uniform mat4 uV, uL; out vec3 vP, vN, vA, vO; out vec4 vT, vS;
void main(){ vec4 p = monde(); vP = p.xyz; vec3 n = vec3(dot(aX.xyz, aN), dot(aY.xyz, aN), dot(aZ.xyz, aN)); mat3 m = mat3(uM);
  vN = m * (n / vec3(dot(m[0], m[0]), dot(m[1], m[1]), dot(m[2], m[2]))); vA = aP; vO = vec3(aO, aN.y); vT = aT; vS = uL * vec4(p.xyz + normalize(vN) * .012, 1.); gl_Position = uV * p; }`,
  `in vec3 vP, vN, vA, vO; in vec4 vT, vS; out vec4 sortie;
uniform vec3 uOeil, uCle; uniform vec4 uC, uK, uR, uZ; uniform int uG; uniform float uNuit; uniform sampler2D uTex; ${OMBRE}
const vec3 CUIR = vec3(.60, .345, .165), FIL = vec3(.95, .88, .74);
float h1(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float bruit(vec2 p);
vec2 plis(vec2 p){ float a = bruit(p) + .5 * bruit(p * 2.3); return vec2(bruit(p + vec2(.12, 0)) + .5 * bruit((p + vec2(.12, 0)) * 2.3) - a, bruit(p + vec2(0, .12)) + .5 * bruit((p + vec2(0, .12)) * 2.3) - a); }
float bruit(vec2 p){ vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f); return mix(mix(h1(i), h1(i + vec2(1, 0)), f.x), mix(h1(i + vec2(0, 1)), h1(i + 1.), f.x), f.y); }
// Boîte à lumière du studio : rectangle net sur le poli, étalé sur le mat.
float boite(vec3 r, vec3 d, vec2 t, float f){ vec3 x = normalize(cross(vec3(0, 1, 0), d)), y = cross(d, x); float k = dot(r, d); if (k <= 0.) return 0.; vec2 q = abs(vec2(dot(r, x), dot(r, y)) / k) - t; return smoothstep(f, -f, max(q.x, q.y)); }
vec3 studio(vec3 r, float g){
  float f = mix(.05, 1.1, g); vec3 bas = mix(vec3(.34, .31, .3), vec3(.1, .12, .18), uNuit), haut = mix(vec3(.8, .87, 1.), vec3(.3, .4, .6), uNuit);
  vec3 c = mix(bas, haut, smoothstep(-.45, .75, r.y)) * mix(.62, .8, g);
  c *= 1. - .55 * (1. - g) * smoothstep(.22, 0., abs(r.y - .02));
  c += vec3(1.9, 1.82, 1.66) * boite(r, normalize(vec3(-.6, .72, .55)), vec2(.5, .34), f) * mix(1., .4, g);
  c += vec3(.95, 1.05, 1.25) * boite(r, normalize(vec3(.96, .3, .1)), vec2(.2, .95), f) * mix(1., .35, g);
  c += vec3(1.1, 1.05, 1.) * boite(r, normalize(vec3(.12, .5, .95)), vec2(1.2, .07), f * .6) * mix(.9, .1, g);
  c += vec3(1., .97, .92) * boite(r, normalize(vec3(.2, .12, .98)), vec2(.75, .42), .5 + f) * .62;
  return c; }
// Un fil sur deux passe dessus. xy : pente, z : teinte du fil, w : creux entre les fils.
vec4 armure(vec2 p){ vec2 c = floor(p), f = fract(p) - .5; float k = mod(c.x + c.y, 2.); vec2 s = k > .5 ? vec2(f.x * 1.9, f.y * .7) : vec2(f.x * .7, f.y * 1.9);
  float t = h1(k > .5 ? vec2(c.x, floor(c.y * .12) + 7.) : vec2(floor(c.x * .12) + 3., c.y + 31.)); return vec4(s, t, smoothstep(.5, .34, k > .5 ? abs(f.x) : abs(f.y))); }
float points(float d, float l, float e, float pas){ return smoothstep(e, e * .4, abs(d)) * smoothstep(.36, .28, abs(fract(l / pas) - .5)); }
void main(){
  vec3 n = normalize(vN), v = normalize(uOeil - vP); if (dot(n, v) < 0. && uG != 3) n = -n;
  vec3 c = uC.rgb; float g = uR.x, metal = uR.y, doux_ = 0., ao = vO.x, cire = uR.z;
  vec3 dx = dFdx(vP), dy = dFdy(vP); vec2 tx = dFdx(vT.xy), ty = dFdy(vT.xy); float det = tx.x * ty.y - tx.y * ty.x;
  vec3 T = abs(det) > 1e-12 ? normalize((dx * ty.y - dy * tx.y) / det) : vec3(1, 0, 0), U = abs(det) > 1e-12 ? normalize((dy * tx.x - dx * ty.x) / det) : vec3(0, 0, 1);
  vec2 pente = vec2(0.); float px = max(length(tx), length(ty));
  if (uG == 1) {
    float bande = vO.y; vec2 q = abs(vT.zw); float cuir = 0., bord = 1.;
    if (bande < uZ.x) { // ruban de la fermeture : sergé serré, plus sombre
      vec2 p = vT.xy * 62.; float w = fract(p.x * .5 + abs(fract(p.y * .25) - .5) * 4.); float net = smoothstep(.02, .006, px);
      c = uK.rgb * mix(1., .8 + .4 * smoothstep(.2, .6, w), net); g = .8; pente.x = (w - .5) * .5 * net; ao *= mix(1., .55, smoothstep(uZ.x - .03, uZ.x, bande));
    } else {
      float d = length(q - uZ.yz) - uZ.w; cuir = 1. - smoothstep(-px, px, d); bord = d;
      float dl = vT.x; 
      if (uR.w > 0.) { vec2 b = abs(vT.zw) - (uR.w - .1); float e = length(max(b, 0.)) + min(max(b.x, b.y), 0.) - .1; float dessus = step(8., bande); if (dessus > .5 && e < .05) { cuir = max(cuir, 1. - smoothstep(-px, px, e)); bord = e; dl = abs(b.x) > abs(b.y) ? vT.y : vT.x; dl = b.x > b.y ? vT.w : vT.z; } }
      if (cuir < 1.) { vec4 a = armure(vT.xy * 44.); float net = smoothstep(.03, .010, px); c = uC.rgb * mix(1., (.72 + .56 * a.z) * mix(.55, 1.08, a.w), net) * (.93 + .14 * bruit(vT.xy * 7.)); pente = a.xy * .62 * net + plis(vT.xy * 1.9) * .5; g = .86; doux_ = 1.;
        c *= 1. - .5 * exp(-max(bord, 0.) / .02) * step(0., bord); }
      if (cuir > 0.) { float gr = bruit(vT.xy * 95.) + .5 * bruit(vT.xy * 210.); vec3 k = CUIR * (.8 + .16 * gr + .16 * bruit(vT.xy * 6.));
        k *= 1. - .45 * smoothstep(-.02, 0., bord); float couture = points(bord + .05, uR.w > 0. && step(8., bande) > .5 && max(q.x, q.y) < uR.w + .02 ? dl : atan(q.y - uZ.z, q.x - uZ.y) * uZ.w, .009, .06); k = mix(k, FIL, couture);
        if (uR.w > 0. && bande > 8.) { vec2 l = vec2(-vT.z, vT.w) / (uR.w * .78); if (max(abs(l.x), abs(l.y)) < 1. && max(q.x, q.y) < uR.w) { vec2 bu = l * .5 + .5; vec4 t = texture(uTex, vec2(bu.x, 1. - bu.y)); k = mix(mix(k, vec3(.93, .89, .82), smoothstep(-.085, -.095, bord)), pow(t.rgb / max(t.a, .001), vec3(2.2)), t.a); } }
        c = mix(c, k, cuir); g = mix(g, .42, cuir); pente = mix(pente, vec2(dFdx(gr), dFdy(gr)) * .25, cuir); doux_ *= 1. - cuir; cire = mix(cire, .5, cuir); }
    }
  } else if (uG == 2) { // doublure matelassée
    vec2 p = mat2(.7071, .7071, -.7071, .7071) * vT.xy / .235; vec2 f = fract(p) - .5; vec2 b = 1. - pow(abs(f) * 2., vec2(5.)); float creux = b.x * b.y; pente = -sign(f) * pow(abs(f) * 2., vec2(4.)) * vec2(b.y, b.x) * 1.5; pente = mat2(.7071, -.7071, .7071, .7071) * pente;
    c *= mix(.62, 1., smoothstep(0., .35, creux)); float l = max(points(f.x - sign(f.x) * .5, p.y * .235, .022, .05), points(f.y - sign(f.y) * .5, p.x * .235, .022, .05)); c = mix(c, uK.rgb, l * smoothstep(.02, .008, px)); g = .62; cire = .35; doux_ = .5;
  } else if (uG == 3) { // papier imprimé, tranche feuilletée
    if (vO.z > .5) { vec2 u = vec2(vT.x, vT.y) * .5 + .5; vec4 t = texture(uTex, uZ.xy + u * uZ.zw); c = mix(uC.rgb, pow(t.rgb, vec3(2.2)), t.a); }
    else { float f = vA.y * uR.w; c = uC.rgb * mix(.82, .6 + .4 * smoothstep(.1, .5, abs(fract(f) - .5) * 2.), smoothstep(.7, .3, fwidth(f))); }
  } else if (uG == 4) { float gr = bruit(vT.xy * 120.) + .5 * bruit(vT.xy * 240.); c *= .84 + .13 * gr; pente = vec2(dFdx(gr), dFdy(gr)) * .3; float l = points(abs(vO.y) - .72, vT.x, .13, .06) * uR.w * step(.0, n.y); c = mix(c, FIL, l); }
  else if (uG == 5) { float b = bruit(vA.xy * vec2(26., 320.)) - .5; g = clamp(g + b * .12, .02, 1.); }
  else if (uG == 7) { vec2 u = vec2(vT.x * uZ.x, .5 - vT.y * uZ.y); if (vT.x > uZ.z) discard; vec4 t = texture(uTex, u); c = pow(t.rgb, vec3(2.2)); }
  n = normalize(n - (T * pente.x + U * pente.y) * (1. - metal));
  vec3 r = reflect(-v, n); float nl = dot(n, uCle), nv = max(dot(n, v), 0.), om = ombre(vS, .0011, 1.);
  float j = mix(clamp(nl, 0., 1.), smoothstep(-.25, 1., nl), .35 * doux_ + .15) * mix(1., om, smoothstep(-.2, .15, nl));
  vec3 ciel = mix(vec3(.80, .88, 1.02), vec3(.42, .54, .78), uNuit), sol = mix(vec3(.62, .57, .55), vec3(.17, .2, .3), uNuit);
  vec3 amb = mix(sol, ciel, n.y * .5 + .5) * .52 + vec3(.18, .2, .24) * max(dot(n, normalize(vec3(.8, .25, .5))), 0.) * mix(1., 1.6, uNuit);
  vec3 l = c * (amb * ao + vec3(1.12, 1.05, .95) * j * .92) * (1. - metal);
  l += c * doux_ * pow(1. - nv, 3.) * 1.1 * (.3 + .7 * j) * ao;
  float fr = pow(1. - nv, 5.); vec3 f0 = mix(vec3(.04), c, metal); vec3 F = f0 + (max(vec3(1. - g), f0) - f0) * fr;
  l += studio(r, g) * F * mix(cire, 1., metal) * mix(ao, 1., .25) * mix(1., mix(.45, 1., om), .8);
  vec3 h = normalize(uCle + v); float a2 = g * g; a2 *= a2; float nh = max(dot(n, h), 0.), dd = nh * nh * (a2 - 1.) + 1.; l += F * min(a2 / (3.1416 * dd * dd), 14.) * .25 * j * mix(cire, 1., metal);
  l *= uR.x < 0. ? 0. : 1.; l = l / (1. + max(max(l.r, max(l.g, l.b)) - .78, 0.) * .62);
  sortie = vec4(pow(max(l, 0.), vec3(1. / 2.2)), 1.);
}`,
]

/* Les deux photos glissées dans la valise sont calculées ici, une seule fois. */
export const PHOTO: Nuanceur = [
  'out vec2 q; void main(){ q = vec2(gl_VertexID % 2, gl_VertexID / 2) * 2.; gl_Position = vec4(q * 2. - 1., 0., 1.); }',
  `in vec2 q; out vec4 sortie; uniform float uS;
float h1(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float b1(vec2 p){ vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f); return mix(mix(h1(i), h1(i + vec2(1, 0)), f.x), mix(h1(i + vec2(0, 1)), h1(i + 1.), f.x), f.y); }
float fbm(vec2 p){ float a = .5, s = 0.; for (int i = 0; i < 6; i++) { s += a * b1(p); p = mat2(1.6, 1.2, -1.2, 1.6) * p; a *= .5; } return s; }
vec3 plage(vec2 p){ // le rivage vu d'en haut
  float d = p.x * .8 + p.y * .55 - .62 + (fbm(p * 2.2) - .5) * .34; float v = fbm(p * 26.);
  vec3 mer = mix(vec3(.45, .80, .74), vec3(.02, .24, .38), smoothstep(0., .62, -d)); mer += (fbm(p * 34. + fbm(p * 8.) * 3.) - .5) * .16;
  vec3 sable = vec3(.87, .74, .56) * (.86 + .22 * v) * mix(.66, 1., smoothstep(0., .07, d)); vec3 c = mix(mer, sable, smoothstep(-.012, .012, d));
  for (int i = 0; i < 3; i++) { float e = d + .03 + float(i) * .085 + (fbm(p * 7. + float(i) * 9.) - .5) * .06; float m = smoothstep(.035, 0., abs(e)) * smoothstep(.32, .62, fbm(p * 30. + float(i))) ; c = mix(c, vec3(1.), m * (1. - float(i) * .25)); }
  vec2 o = p - vec2(.98, .74); float k = length(o), a = atan(o.y, o.x); float par = smoothstep(.085, .082, k); c *= 1. - .35 * smoothstep(.1, .05, length(o - vec2(.03, -.035))); c = mix(c, mix(vec3(.96, .95, .92), vec3(.80, .23, .12), step(0., sin(a * 5.))) * (.8 + .25 * dot(normalize(o + 1e-4), vec2(-.6, .7))), par); return c; }
vec3 soir(vec2 p){ // le soleil se couche sur la mer
  float hz = .44; vec2 s = vec2(.86, .53); float d = length(p - s); vec3 c;
  if (p.y > hz) { float k = (p.y - hz) / (1. - hz); c = mix(vec3(1., .55, .22), vec3(.16, .28, .52), pow(k, .62)); float n = fbm(vec2(p.x * 2.2, p.y * 9.) + 3.); c = mix(c, mix(vec3(1., .47, .28), vec3(.36, .28, .42), k * 1.4), smoothstep(.48, .74, n) * .85); c += vec3(1., .72, .36) * exp(-d * 5.) * .7; c = mix(c, vec3(1., .96, .8), smoothstep(.062, .056, d)); }
  else { float z = (hz - p.y) / hz; float v = fbm(vec2(p.x * 9., 14. / (z + .12))); c = mix(vec3(.95, .52, .27), vec3(.05, .13, .25), pow(z, .5)); c += (v - .5) * vec3(.3, .2, .18); float l = smoothstep(.05 + z * .2, 0., abs(p.x - s.x) * (.6 + v)); c += vec3(1., .66, .3) * l * smoothstep(.4, .7, v) * 1.1; }
  vec2 b = (p - vec2(.36, hz - .03)) * 7.; float voile = step(0., b.y - .12) * step(b.y, 1.25) * step(-.36 * (1.25 - b.y), b.x) * step(b.x, .5 * (1.25 - b.y)) * step(.02, abs(b.x)); float coque = step(abs(b.x), .52 - max(0., .1 - b.y) * .9) * step(-.08, b.y) * step(b.y, .1); c = mix(c, vec3(.13, .1, .16), max(voile * .92, coque)); return c; }
void main(){ vec2 p = q * vec2(1.333, 1.); vec3 c = uS < .5 ? soir(p) : plage(p); c *= 1. - .18 * dot(q - .5, q - .5) * 2.; sortie = vec4(pow(clamp(c, 0., 1.), vec3(.92)), 1.); }`,
]
