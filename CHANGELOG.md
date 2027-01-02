# Journal des versions

## 0.1.2 (2 janvier 2027)

Application Linux : un composant du système de messages D-Bus (zbus 5.19.3) est corrigé, il pouvait bloquer un service (RUSTSEC-2026-0752).

Application Android :

- Gros fichiers : l'enregistrement se fait par morceaux, sans épuiser la mémoire. Un fichier ou un dossier incomplet est effacé, avec un message clair.
- Fermer la feuille de partage ne fait plus croire à un échec.
- La touche Retour ferme le menu, revient à l'accueil, puis réduit l'application sans perdre l'archive ouverte.
- Boutons plus grands, plus d'effet de survol bloqué après un appui, affichage hors des barres du téléphone.

## 0.1.1 (30 décembre 2026)
- L'application installée peut servir un autre logiciel sans ouvrir de fenêtre (`--service`). Premier usage : Em@il contrôle les archives reçues par email.
- Une archive vide, ou précédée de données que personne n'a lues, n'est plus annoncée « saine » : l'analyse est « indisponible ».
- Un contrôle trop long est inachevé, plus « suspect ».
- Service local : rapport de taille bornée (`omittedFindings` dit combien de constats manquent), et copies temporaires effacées à l'arrêt.

## 0.1.0 (29 décembre 2026)
Première version publique.
- 23 formats lus, 15 créés ; ZIP, 7z et TAR modifiables.
- Extraction contrôlée, plafonds réglables, analyse à six résultats, AMSI et ClamAV.
- Applications Windows, macOS, Linux et Android ; version navigateur hors ligne ; projet iOS.
- Commande `kzip`, service local, bibliothèque Rust, client TypeScript.
