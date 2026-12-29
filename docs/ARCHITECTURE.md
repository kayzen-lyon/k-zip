# Architecture

```
 bureau (Tauri)   web / Android / iOS   ligne de commande   autres logiciels
      │                   │                    │                   │ HTTP local
      │             kzip-wasm (Worker)      kzip-cli            kzip-api
      └───────────┬───────┴────────────┬───────┴───────────────────┘
            kzip-security  ──────►  kzip-core
         (contenu, AMSI, ClamAV)   (formats, extraction, création)
```

## kzip-core

| Module | Rôle |
|---|---|
| `detect` | Reconnaît le format dans le contenu ; l'extension ne sert qu'aux formats sans signature |
| `formats/*` | Un adaptateur par format : lister, lire, signaler les bizarreries. Jamais d'écriture sur le disque |
| `control` | `Control` (annulation, progression) et `Guard` (plafonds). Tout octet décompressé y est compté |
| `paths` | Nettoie les chemins : `..`, racines, noms réservés, flux NTFS, caractères invisibles |
| `extract` | Seul module qui écrit des fichiers extraits : fichier provisoire, contrôle, puis publication d'un seul geste |
| `create`, `edit`, `split`, `salvage` | Création, conversion, modification, volumes, sauvetage |
| `inspect` | Liste et constats de structure, sans extraire |

La fonctionnalité `native` regroupe l'accès au disque ; sans elle, le moteur se compile pour WebAssembly.

### Trajet d'une extraction
1. `Archive::open` reconnaît le format.
2. La liste donne le total annoncé ; l'espace disque est vérifié.
3. L'adaptateur livre chaque entrée sous forme de lecteur, enveloppé par `Guard`.
4. `extract` nettoie le chemin, crée les dossiers un à un en refusant de traverser un lien, écrit dans un fichier provisoire.
5. L'inspecteur (`kzip-security`) accepte, refuse, ou signale qu'il n'a pas pu contrôler.
6. Le fichier prend son nom, reçoit sa date et la marque « venu d'Internet ». Les liens sont créés en dernier.
7. En cas d'erreur grave ou d'annulation, ce qui a été créé est effacé, et rien d'autre.

## kzip-security
Le trait `Scanner` a trois réponses : rien trouvé, menace, indisponible. L'analyse descend dans les archives imbriquées et conclut par l'un des six résultats. « Sain » suppose que **tout** a été lu et contrôlé.

## Interface
Une seule application React. Elle parle à l'interface `Backend`, qui a deux réalisations : `desktop.ts` (commandes Tauri) et `web.ts` (moteur WebAssembly dans un Worker, aussi utilisé par Android et iOS). Les travaux passent tous par `state/jobs.ts` : progression, annulation, historique.

## Service local
`kzip-api` n'écoute que sur 127.0.0.1, exige un jeton, vérifie `Host`, refuse toute requête portant `Origin`, et n'écrit que sous la racine donnée au démarrage. Description : [openapi.yaml](openapi.yaml). Client : `packages/sdk`.
