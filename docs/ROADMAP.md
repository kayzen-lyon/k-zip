# Feuille de route

Aucune date promise : chaque étape sort quand ses critères sont remplis.

## 0.1 : première version publique (décembre 2026)
Voir [PRD](PRD.md#périmètre-de-la-version-01).

## 0.2 : éprouver
- Essais réels sur macOS, sur plusieurs Linux et sur téléphones ; statuts mis à jour sur le site.
- Essais avec lecteurs d'écran (NVDA, VoiceOver, TalkBack).
- Fuzzing continu de chaque adaptateur.
- CAB : lecture en une passe.
- **Critère** : aucun ticket « perte de données » ouvert.

## 0.3 : intégrer
- Pièces jointes d'Em@il by KAYZEN contrôlées par le service local : écrit et essayé sous Windows (0.1.1) ; macOS et Linux restent à faire.
- Publication de `kzip-core` sur crates.io et du client sur npm.
- WinGet, Homebrew, Flathub.
- **Critère** : une intégration réelle tient un mois sans incident.

## 0.4 : mobile natif
- Moteur Rust natif sur Android puis iOS, sans plafond de 1 Go ; ouverture depuis le menu de partage.
- App Store et Play Store, si l'inscription payante est décidée.

## 1.0 : promettre la stabilité
- Interface Rust, ligne de commande et service local gelés.
- Audit de sécurité externe publié.
- Installateurs signés sous Windows et macOS, si l'achat des certificats est décidé.

## Plus tard, à discuter
WIM, DMG, SquashFS (licences à vérifier) ; tâches planifiées ; parité de récupération ; autres langues.

## Non
Création RAR, publicité, télémétrie, fonctions réservées à une version payante.
