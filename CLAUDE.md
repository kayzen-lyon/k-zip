# K. Zip : consignes pour Claude Code

Archiveur libre (MIT) de KAYZEN. Réponds et écris en français : messages, commits, commentaires, documentation.

## Avant de modifier
- Lis `docs/ARCHITECTURE.md`, puis `docs/ADR.md` si tu touches à un choix de fond.
- Le moteur (`crates/kzip-core`) ne connaît ni l'interface, ni le réseau.

## Règles qui ne se négocient pas
1. **Une seule porte vers le disque** : `extract.rs`. Un adaptateur de format lit, il n'écrit jamais.
2. **Tout octet décompressé passe par `Guard`.** Si une bibliothèque fabrique ou réserve de la mémoire elle-même, borne-la avant.
3. **Un contenu non lu n'est jamais « sain ».** Dans le doute : « Analyse indisponible ».
4. **Aucune perte silencieuse** : ce qui est écarté figure dans le rapport.
5. Pas de réseau, de télémétrie ni de cryptographie maison. `unsafe` interdit, sauf l'appel AMSI.
6. Pas de création RAR, pas de code UnRAR, GPL ou LGPL lié au programme.
7. Aucune logique d'archive dans React : l'interface parle à `Backend` (`app/src/engine/backend.ts`).
8. Rien de propriétaire ici : Kayzen Security se branche par AMSI, Em@il par le service local.

## Ajouter un format
Un fichier dans `formats/`, une ligne dans `detect.rs`, `adapter()` et `CAPABILITIES`. Puis : aller-retour, fichier produit par un autre logiciel (`compatibilite.rs`), graine dans `hasard.rs`, licence vérifiée par `cargo deny check`.

## Vérifier
```sh
bash scripts/tests.sh                  # suites Rust, en parallèle
cargo clippy --workspace --all-targets -- -D warnings
pnpm typecheck && pnpm test
pnpm --filter app e2e                  # demande pnpm wasm et build:web
pnpm site:construire && node app/e2e/site.mjs http://localhost:5318
```
Toute correction de sécurité commence par un essai qui échoue dans `attaques.rs`.

## Textes
Vouvoiement, phrases courtes, limites dites franchement. Un statut « Disponible » suppose un fichier publié dans `site/publications.json`. Tous les textes de l'application sont dans `app/src/i18n`.
