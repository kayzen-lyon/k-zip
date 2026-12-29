# K. Zip : document produit

## Problème
Ouvrir une pièce jointe compressée est un geste quotidien et un point d'entrée courant pour les pirates. Les archiveurs connus sont soit payants, soit gratuits mais pensés pour des initiés. Peu expliquent, avant l'extraction, ce qu'une archive contient de douteux.

## Promesse
Un archiveur libre et gratuit qui traite chaque archive reçue comme un fichier écrit par un inconnu, et le dit simplement.

## Pour qui
| Public | Besoin | Réponse |
|---|---|---|
| Indépendant, TPE | Ouvrir et envoyer sans se tromper | Trois actions, mode simple, français |
| Utilisateur averti | Formats, conversion, réparation | Mode expert, ligne de commande |
| Développeur | Un moteur fiable à intégrer | Bibliothèque Rust, service local, client TypeScript, licence MIT |
| Produits KAYZEN | Contrôler les pièces jointes | Service local et AMSI, sans dépendance cachée |

## Périmètre de la version 0.1
**Obligatoire, livré** : lecture de 23 formats, création de 15 ; extraction sûre et plafonds réglables ; analyse et six résultats ; AES-256 ; aperçu, conversion, modification, réparation, volumes, doublons, empreintes ; Windows, macOS, Linux, Android, web hors ligne ; français et anglais ; ligne de commande, service local, clients.

**Hors périmètre** : création RAR, formats sous licence restrictive, synchronisation en ligne, compte, mesure d'usage, antivirus maison.

## Exigences
1. Toute opération longue s'annule et montre sa progression.
2. Aucun fichier existant n'est écrasé sans choix explicite.
3. Aucun fichier incomplet n'est visible après un échec.
4. Aucune requête réseau à l'initiative du logiciel.
5. Chaque élément écarté figure dans le rapport, avec sa raison.
6. Accessibilité : clavier complet, contrastes AA, cibles de 44 px, animations réductibles.
7. La version communautaire fonctionne entièrement sans service KAYZEN.

## Mesures de réussite
Sans télémétrie, on regarde ce qui est public : tickets d'archives mal lues et délai de correction, failles signalées et corrigées, téléchargements comptés par GitHub, contributions extérieures.

## Risques
| Risque | Réponse |
|---|---|
| Avertissement SmartScreen qui fait fuir | Annoncé avant le téléchargement, empreintes publiées ; certificat à étudier |
| Bibliothèque de format fragile | Essais aléatoires, plafonds, paniques contenues |
| Confusion « Sain » = sûr | Texte systématique, vocabulaire à six résultats |
| Un seul mainteneur | Documentation, CI, règles d'architecture écrites |
