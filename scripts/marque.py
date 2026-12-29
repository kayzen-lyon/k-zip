"""Tire du logo source les fichiers de marque : emblème détouré, icônes, favicon.

Usage : python scripts/marque.py   (Pillow, NumPy et SciPy requis)
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from scipy import ndimage as nd

RACINE = Path(__file__).resolve().parent.parent
MARQUE = RACINE / "assets" / "marque"
ICONES = RACINE / "assets" / "icones"
CADRE = (728, 200, 1272, 662)  # l'emblème, sans son ombre ni le texte


def detourer() -> Image.Image:
    source = Image.open(MARQUE / "logo-source.jpg").convert("RGB")
    px = np.asarray(source.crop(CADRE), dtype=float)
    # Le fond est un léger dégradé : on l'estime par un plan, sur les pixels clairs.
    lignes, colonnes = np.indices(px.shape[:2])
    base = np.stack([lignes, colonnes, np.ones_like(lignes)], axis=-1).astype(float)
    clair = px.min(axis=2) > 232
    plan, *_ = np.linalg.lstsq(base[clair], px[clair], rcond=None)
    fond = base @ plan
    ecart = np.linalg.norm(px - fond, axis=2)
    alpha = np.clip((ecart - 20) / 84, 0, 1)
    # L'intérieur est opaque : seuls les bords gardent une transparence.
    plein = nd.binary_erosion(alpha > 0.5, iterations=2)
    alpha[plein] = 1
    alpha[nd.binary_opening(alpha > 0.05, iterations=1) == 0] = 0
    a = alpha[..., None]
    couleur = np.where(a > 0, (px - fond * (1 - a)) / np.maximum(a, 0.05), px)
    return Image.fromarray(np.dstack([np.clip(couleur, 0, 255), alpha * 255]).astype("uint8"), "RGBA")


def sans_circuits(embleme: Image.Image) -> Image.Image:
    """Retire les fins circuits latéraux : illisibles à petite taille."""
    px = np.asarray(embleme).copy()
    masque = px[..., 3] > 40
    yy, xx = np.ogrid[-7:8, -7:8]
    epais = nd.binary_opening(masque, structure=xx**2 + yy**2 <= 49)
    garde = nd.binary_dilation(epais, iterations=2)
    zone = np.zeros_like(masque)
    haut, bas, gauche, droite = 355 - CADRE[1], 512 - CADRE[1], 866 - CADRE[0], 1134 - CADRE[0]
    zone[haut:bas, :gauche] = True
    zone[haut:bas, droite:] = True
    px[zone & ~garde, 3] = 0
    image = Image.fromarray(px, "RGBA")
    return image.crop(image.getbbox())


def icone(motif: Image.Image, cote: int, marge: float, rayon: float) -> Image.Image:
    grand = cote * 2
    toile = Image.new("RGBA", (grand, grand))
    fond = Image.new("RGBA", (grand, grand), (255, 255, 255, 255))
    masque = Image.new("L", (grand, grand))
    ImageDraw.Draw(masque).rounded_rectangle((0, 0, grand - 1, grand - 1), radius=int(grand * rayon), fill=255)
    toile.paste(fond, mask=masque)
    place = int(grand * (1 - 2 * marge))
    echelle = place / max(motif.size)
    m = motif.resize((round(motif.width * echelle), round(motif.height * echelle)), Image.LANCZOS)
    m = m.filter(ImageFilter.UnsharpMask(radius=2, percent=60, threshold=2))
    toile.alpha_composite(m, ((grand - m.width) // 2, (grand - m.height) // 2))
    return toile.resize((cote, cote), Image.LANCZOS)


def main() -> None:
    ICONES.mkdir(parents=True, exist_ok=True)
    entier = detourer()
    embleme = entier.crop(entier.getbbox())
    embleme.save(MARQUE / "embleme.png", optimize=True)
    embleme.save(MARQUE / "embleme.webp", quality=92, method=6)
    simple = sans_circuits(entier)
    simple.save(MARQUE / "embleme-simple.png", optimize=True)
    icone(simple, 1024, 0.10, 0.22).save(ICONES / "icone-1024.png", optimize=True)
    icone(simple, 512, 0.10, 0.22).save(ICONES / "icon-512.png", optimize=True)
    icone(simple, 192, 0.09, 0.22).save(ICONES / "icon-192.png", optimize=True)
    icone(simple, 512, 0.20, 0).save(ICONES / "icon-maskable-512.png", optimize=True)
    icone(simple, 180, 0.10, 0).convert("RGB").save(ICONES / "apple-touch-icon.png", optimize=True)


if __name__ == "__main__":
    main()
