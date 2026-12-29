# Décisions d'architecture

## 1. Un moteur en Rust, des bibliothèques Rust
**Décision.** Le moteur est écrit en Rust et s'appuie sur des bibliothèques Rust, plutôt que sur 7-Zip ou libarchive.
**Pourquoi.** Lire un fichier hostile est le métier d'un archiveur ; la sûreté mémoire y compte plus qu'ailleurs. Le même code se compile pour le bureau, le serveur et le navigateur.
**Prix à payer.** Certains formats rares de 7-Zip manquent, et des bibliothèques jeunes peuvent paniquer : `Archive` transforme ces paniques en erreurs.

## 2. Tauri pour le bureau, Capacitor pour le mobile
**Décision.** Une seule interface web, dans Tauri sur ordinateur et dans Capacitor sur téléphone.
**Pourquoi.** Un installateur de quelques mégaoctets, un accès direct au moteur, une interface à maintenir.
**Prix à payer.** Sur mobile, le moteur tourne en WebAssembly : 1 Go par archive, pas d'antivirus.

## 3. L'antivirus de la machine, pas le nôtre
**Décision.** AMSI sous Windows, `clamd` ailleurs. K. Zip n'embarque ni moteur ni signatures.
**Pourquoi.** Des signatures périmées rassurent à tort. AMSI donne la parole à l'antivirus que l'utilisateur a choisi. Les produits KAYZEN s'y branchent sans qu'un code propriétaire entre dans ce dépôt.

## 4. Six résultats, jamais « sans danger »
**Décision.** Sain, Suspect, Malveillant, Chiffré non analysable, Analyse indisponible, Erreur d'analyse.
**Pourquoi.** Une analyse qui n'a pas pu tout lire ne doit pas ressembler à une bonne nouvelle.

## 5. Lire le RAR, ne pas en créer
**Décision.** Lecture seule, avec la bibliothèque `rars` (Apache-2.0). Ni `unrar`, ni création.
**Pourquoi.** La licence du code UnRAR interdit de s'en servir pour recréer l'algorithme de compression RAR, propriété de son auteur ; elle est incompatible avec la liberté que promet la licence MIT.

## 6. Zstandard : deux bibliothèques
**Décision.** `zstd` partout, sauf dans le navigateur où `ruzstd` le remplace. `zstd` embarque la version officielle en C : sa traduction Rust n'est encore qu'une préversion.
**Prix à payer.** Dans le navigateur, un seul niveau de compression, et pas de création de ZIP en Zstandard.

## 7. Capacitor et WebAssembly plutôt que le moteur natif sur Android
**Décision.** Même paquet web que le navigateur, sans permission Internet.
**Pourquoi.** Un seul moteur à éprouver pour la première version. Le passage au natif est dans la feuille de route.

## 8. Pas de vérification automatique des mises à jour
**Décision.** K. Zip ne contacte aucun serveur. Les nouvelles versions s'annoncent sur le site et GitHub.
**Prix à payer.** L'utilisateur doit venir voir. Une vérification à la demande, par un bouton, reste possible.

## 9. Pas de certificat de signature pour l'instant
**Décision.** Les installateurs Windows et macOS ne sont pas signés ; leurs empreintes SHA-256 sont publiées et l'avertissement est annoncé avant le téléchargement.
**Pourquoi.** Ces certificats sont payants. L'APK Android, lui, est signé avec la clé de K. Zip.
