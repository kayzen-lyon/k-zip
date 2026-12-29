<p align="center"><img src="assets/marque/embleme.png" alt="" width="140" /></p>
<h1 align="center">K. Zip</h1>
<p align="center">Compresser, extraire et vérifier vos archives. Gratuit, sans publicité, sans mesure d'usage.<br />
<a href="https://zip.kayzen-lyon.com">Site</a> · <a href="https://zip.kayzen-lyon.com/telecharger">Télécharger</a> · <a href="https://zip.kayzen-lyon.com/app/">Essayer dans le navigateur</a></p>

![K. Zip signale une archive suspecte](assets/captures/securite.png)

## Ce que fait K. Zip

- Ouvre 23 formats, dont ZIP, 7z, RAR, TAR, ISO, CAB, DEB et RPM. En crée 15. [Tableau complet](docs/FORMATS.md).
- Contrôle chaque archive **avant** d'écrire : chemins piégés, bombes de décompression, liens, doubles extensions, programmes déguisés.
- Consulte l'antivirus de la machine : AMSI sous Windows, ClamAV sous Linux et macOS.
- Chiffre en AES-256 (ZIP et 7z), convertit, modifie, répare, découpe et cherche les doublons.
- Existe en application de bureau, application Android, page web hors ligne, ligne de commande, service local et bibliothèque Rust.

K. Zip ne crée pas de RAR ([pourquoi](docs/ADR.md#5-lire-le-rar-ne-pas-en-créer)) et n'annonce jamais qu'une archive est « sans danger » ([limites](docs/SECURITY.md)).

## Ligne de commande

```sh
kzip create devis.7z dossier/ --password
kzip extract recu.zip -o sortie/ --strict
kzip scan piece-jointe.zip --json     # code 3 : suspect ou malveillant
kzip serve --root ./depot             # service local pour vos logiciels
```

## Compiler

Il faut Rust 1.95, Node 26 et pnpm 11, plus les [prérequis de Tauri](https://tauri.app/start/prerequisites/) pour le bureau.

```sh
cargo test                            # moteur, sécurité, CLI, API
cargo build --release -p kzip-cli     # la commande kzip

pnpm install
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli        # même version que dans Cargo.lock
pnpm wasm && pnpm app                 # application web, sur le port 5317
pnpm --filter app tauri build         # application de bureau
```

## Se repérer

| Dossier | Contenu |
|---|---|
| `crates/kzip-core` | Formats, extraction sûre, création, réparation |
| `crates/kzip-security` | Analyse du contenu, AMSI, ClamAV |
| `crates/kzip-cli`, `kzip-api`, `kzip-wasm` | Ligne de commande, service local, navigateur |
| `app` | Interface React, bureau (Tauri), Android et iOS (Capacitor) |
| `packages` | Moteur web et client TypeScript |
| `site` | zip.kayzen-lyon.com |
| `docs` | [Architecture](docs/ARCHITECTURE.md), [décisions](docs/ADR.md), [menaces](docs/THREAT_MODEL.md), [produit](docs/PRD.md), [feuille de route](docs/ROADMAP.md) |

## Licence

[MIT](LICENSE). Les bibliothèques utilisées sont listées dans [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Les noms et logos K. Zip et KAYZEN ne sont pas couverts par la licence.

Une faille ? Passez par le [signalement privé](docs/SECURITY.md), pas par un ticket public.
