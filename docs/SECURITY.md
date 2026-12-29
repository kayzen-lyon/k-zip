# Sécurité

## Signaler une faille
N'ouvrez pas de ticket public. Utilisez **Security → Report a vulnerability** sur [le dépôt](https://github.com/kayzen-lyon/k-zip/security/advisories/new), ou écrivez à contact@kayzen-lyon.fr. Donnez la version, les étapes et, si possible, une archive d'exemple. Nous vous tiendrons informé et vous citerons si vous le souhaitez.

Seule la dernière version publiée reçoit des corrections.

## Les plafonds

| Plafond | Normal | Serré (`--strict`, service local) |
|---|---|---|
| Total décompressé | 200 Gio | 2 Gio |
| Un seul fichier | 100 Gio | 1 Gio |
| Entrées | 1 000 000 | 50 000 |
| Rapport de compression | 300, au-delà de 100 Mio | 150, au-delà de 32 Mio |
| Archives imbriquées | 3 niveaux | 3 niveaux |
| Mémoire d'un décodeur | 2 Gio | 512 Mio |
| Durée | libre | 120 s |

## Ce que veut dire « Sain »
Tout a été lu, aucun contrôle n'a rien relevé, et au moins un antivirus a répondu. Ce n'est **pas** une garantie : une menace récente peut être inconnue de l'antivirus.

Un fichier de plus de 128 Mio n'est pas soumis à l'antivirus ; le résultat devient « Analyse indisponible ».

## Chiffrement
AES-256 par les bibliothèques `zip` et `sevenz-rust2`. ZipCrypto est lu, jamais écrit. Les noms ne sont cachés qu'avec 7z, si vous le demandez.

## État des vérifications
Aucun audit externe. Une relecture interne assistée par IA a été menée avant la version 0.1.0 ; ses constats importants ont été corrigés et couverts par des essais. Le détail des menaces et des risques acceptés est dans [THREAT_MODEL.md](THREAT_MODEL.md).
