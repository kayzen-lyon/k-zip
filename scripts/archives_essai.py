"""Fabrique les petites archives des essais de l'interface : une saine, une piégée."""
import io
import sys
import zipfile
from pathlib import Path

DOSSIER = Path(__file__).resolve().parent.parent / "app" / "e2e" / "archives"
DATE = (2026, 12, 1, 9, 30, 0)


def ajoute(z: zipfile.ZipFile, nom: str, contenu: bytes) -> None:
    z.writestr(zipfile.ZipInfo(nom, DATE), contenu, zipfile.ZIP_DEFLATED)


def main() -> None:
    DOSSIER.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(DOSSIER / "chantier.zip", "w") as z:
        ajoute(z, "Chantier Bellecour/lisez-moi.txt", "Bonjour, voici les pièces du chantier.\n".encode() * 40)
        ajoute(z, "Chantier Bellecour/devis/devis-014.csv", b"poste;prix\npeinture;1200\n" * 900)
        ajoute(z, "Chantier Bellecour/devis/devis-015.csv", b"poste;prix\nparquet;3400\n" * 500)
        ajoute(z, "Chantier Bellecour/plans/rez-de-chaussee.svg", b"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 9 9'><path d='M1 1h7v7H1z'/></svg>" * 1)
        ajoute(z, "Chantier Bellecour/plans/notes.md", b"# Plans\n\nCotes verifiees.\n" * 300)
    with zipfile.ZipFile(DOSSIER / "facture-urgente.zip", "w") as z:
        ajoute(z, "facture.pdf.exe", b"MZ" + bytes(400))
        ajoute(z, "../../demarrage/lance.bat", b"@echo off\r\n")
        ajoute(z, "lisez-moi.txt", b"Ouvrez vite la facture.\n")


if __name__ == "__main__":
    sys.exit(main())
