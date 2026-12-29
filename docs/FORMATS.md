# Formats

Produit par `kzip formats --json` : ce tableau est celui que le moteur applique.

| Format | Extensions | Lire | Créer | Modifier | Chiffrer | Déchiffrer | Remarque |
|---|---|---|---|---|---|---|---|
| ZIP | `zip` `zipx` `jar` `apk` `epub` `cbz` | oui | oui | oui | oui | oui | Chiffrement AES-256 à la création. L'ancien ZipCrypto est lu, jamais écrit. |
| 7Z | `7z` `cb7` | oui | oui | oui | oui | oui | AES-256, noms de fichiers chiffrés en option. |
| RAR | `rar` `cbr` | oui |  |  |  | oui | Lecture seule : la licence du format réserve sa création à WinRAR. |
| TAR | `tar` | oui | oui | oui |  |  |  |
| TAR.GZ | `tar.gz` `tgz` | oui | oui | oui |  |  |  |
| TAR.BZ2 | `tar.bz2` `tbz2` | oui | oui | oui |  |  |  |
| TAR.XZ | `tar.xz` `txz` | oui | oui | oui |  |  |  |
| TAR.ZST | `tar.zst` `tzst` | oui | oui | oui |  |  |  |
| TAR.LZ4 | `tar.lz4` | oui | oui | oui |  |  |  |
| TAR.BR | `tar.br` `tbr` | oui | oui | oui |  |  |  |
| GZ | `gz` | oui | oui |  |  |  | Un seul fichier. |
| BZ2 | `bz2` | oui | oui |  |  |  | Un seul fichier. |
| XZ | `xz` | oui | oui |  |  |  | Un seul fichier. |
| ZST | `zst` | oui | oui |  |  |  | Un seul fichier. |
| LZ4 | `lz4` | oui | oui |  |  |  | Un seul fichier. |
| BR | `br` | oui | oui |  |  |  | Un seul fichier. |
| LZMA | `lzma` | oui |  |  |  |  | Un seul fichier. |
| CAB | `cab` | oui |  |  |  |  |  |
| ISO | `iso` | oui |  |  |  |  | ISO 9660, Joliet et Rock Ridge. |
| AR / DEB | `deb` `ar` `a` | oui |  |  |  |  |  |
| RPM | `rpm` | oui |  |  |  |  |  |
| CPIO | `cpio` | oui |  |  |  |  | Variante « newc ». |
| LHA / LZH | `lzh` `lha` | oui |  |  |  |  |  |

Dans le navigateur et sur téléphone : 1 Gio par archive, un seul niveau pour Zstandard, pas de création de ZIP en Zstandard.
