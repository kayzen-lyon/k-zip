# Modèle de menace

## Ce que l'on protège
Les fichiers de l'utilisateur, son dossier de destination, sa machine (disque, mémoire, processeur) et sa vie privée.

## Qui attaque
L'auteur d'une archive reçue par e-mail ou téléchargée. Il choisit chaque octet. On ne se défend pas contre un programme déjà installé sur la machine avec les droits de l'utilisateur.

| Menace | Parade | Essai |
|---|---|---|
| Écriture hors du dossier (`..`, racine, `C:`, flux NTFS) | `paths::clean`, refus signalé | `zip_slip`, `tar_slip`, essai aléatoire |
| Écriture à travers un lien | Dossiers créés un à un sans suivre de lien ; liens créés en dernier | `ecriture_a_travers_un_lien` |
| Bombe de décompression | `Guard` compte les octets produits ; seconde barrière dans `extract` | tests de `control.rs`, `tar_creux_arrete` |
| En-tête qui réclame des Go de mémoire | En-têtes AR vérifiés, en-têtes TAR plafonnés, dictionnaires LZMA et XZ bornés | `ar_mensonger_refuse`, `nom_tar_demesure_refuse` |
| Panique d'une bibliothèque | Convertie en erreur, extraction annulée proprement | `hasard.rs` |
| Fichier non lu présenté comme sain | Erreur par entrée, drapeau « incomplet » | `lha_inconnu_jamais_vide` |
| Doublons cachés dans un ZIP | Constat grave, verdict « Suspect » | `doublon_cache_signale` |
| Programme déguisé | Extension double, sens de lecture inversé, type réel comparé | `analyse.rs` |
| Marque « venu d'Internet » perdue | Recopiée à l'extraction, la conversion, la modification et la réparation | voir `motw.rs` |
| Page web qui parle au service local | 127.0.0.1, `Host` vérifié, `Origin` refusé, jeton de 256 bits | `kzip-api/tests/api.rs` |
| Logiciel tiers qui oublie le service, ou jeton lu dans la liste des programmes | Mode `--service` : jeton par l'entrée standard, port au hasard, arrêt dès que l'appelant disparaît, extraction désactivée | `app/src-tauri/src/service.rs` |
| Faux service antivirus | Aucune adresse dans un dossier ouvert à tous (`/tmp`) | relecture |

## Risques acceptés
- **Course locale** : un programme qui peut écrire dans la destination pourrait remplacer un dossier par un lien entre la vérification et l'usage.
- **CAB** : extraire de nombreux fichiers d'un même bloc le relit depuis le début. L'annulation et la durée maximale l'arrêtent.
- **ZIP chiffré en XZ ou LZMA** : le dictionnaire n'est pas borné séparément ; seuls le total et le rapport de compression le limitent.
- **Sans antivirus enregistré sous Windows**, le comportement d'AMSI n'a pas été éprouvé sur une machine réelle.
- **Mots de passe** : ils restent en mémoire le temps de l'opération et ne sont pas effacés activement.
