# Licences

- **K. Zip** : MIT, voir [LICENSE](../LICENSE). Usage commercial, modification et redistribution libres, en conservant la mention.
- **Noms et logos** K. Zip et KAYZEN : non couverts. Une version modifiée doit porter un autre nom.
- **Bibliothèques** : uniquement des licences permissives, contrôlées par `cargo deny check` (`deny.toml`) à chaque changement. Liste : [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md), [SBOM.spdx.json](../SBOM.spdx.json).
- **MPL-2.0** : quelques bibliothèques de Tauri. Utilisées sans modification ; leur code source reste disponible chez leurs auteurs.
- **Site** : son gabarit vient d'un autre site du même éditeur, republié ici sous MIT. Polices Outfit et Plus Jakarta Sans : SIL OFL 1.1.

## Écarté
| Projet | Raison |
|---|---|
| UnRAR, crate `unrar` | Interdit de recréer l'algorithme RAR : restriction incompatible avec MIT |
| 7-Zip (`7z.dll`) | LGPL avec restriction unRAR ; inutile, le moteur est en Rust |
| `wim`, `wimlib` | GPL, LGPL ou EUPL |
| Code de PeaZip et NanaZip | Étudiés pour leurs fonctions, aucun code repris |

RAR est une marque de son propriétaire. K. Zip lit ce format avec `rars` (Apache-2.0) et n'en crée pas.
