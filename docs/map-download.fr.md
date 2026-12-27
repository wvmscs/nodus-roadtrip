<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Télécharger la carte dans l'appli

Le motard obtient la carte de la balade dans l'appli, avant le départ, par le réseau
mobile. Aucun fichier à fabriquer ni à choisir à la main. Ensuite la carte marche sans
réseau, et aucun serveur de cartes ne voit où roule le groupe (conception, § 6.10). Sur
iOS, l'appli montre la carte d'Apple à la place ([`ios.fr.md`](ios.fr.md), I16) : ce
document vaut pour Android. Version
de référence en anglais : [`map-download.md`](map-download.md) ; les tableaux des sections
2 et 3 y sont les mêmes, avec les mêmes numéros.

## 1. Les écrans

1. Pas encore de carte : une ligne « Pas encore de carte », un bouton « Télécharger la
   carte ».
2. Choisir la zone : « Autour de moi » avec un rayon de 25, 50 ou 100 km (position GPS),
   ou une ville tapée par le motard. La zone est dessinée ; la taille est affichée avant
   le téléchargement.
3. Le téléchargement : une barre, les mégaoctets faits et restants ; « Annuler ». Il
   continue quand le motard quitte l'écran.
4. Les cartes du téléphone : nom, rayon, taille, date ; « Supprimer » ; « Télécharger une
   autre zone ». La carte à l'arrêt montre les zones gardées.

## 2. Exigences (M1 à M11, avec M5b et M8b)

- M1 : sans carte, l'écran à l'arrêt ne montre que la ligne et le bouton de l'écran 1.
- M2 : la zone est un carré qui contient le cercle du rayon, des zooms 0 à un zoom maximum
  en réglage, 14 par défaut (la carte agrandit le zoom 14 au-delà).
- M3 : seules les tuiles de la zone sont téléchargées (en-tête, répertoire racine,
  répertoires feuilles utiles, données) ; les plages distantes de moins de 64 Kio sont
  regroupées en une requête.
- M4 : la taille affichée avant est la somme des tuiles de la zone, lue dans les
  répertoires.
- M5 : le fichier écrit est une archive PMTiles v3 valide, groupée, avec les métadonnées
  de la source, les limites de la zone et « © OpenStreetMap ».
- M5b : l'archive ne change pas pendant un téléchargement : l'`ETag` de la première
  réponse part en `If-Match` avec chaque plage suivante ; un `412` relance une fois le
  téléchargement depuis le début, avec l'`ETag` que la source a alors ; un second `412`
  donne une ligne. Une source sans `ETag`, ou avec seulement un `ETag` faible (`W/"…"`,
  que `If-Match` ne reconnaît jamais, RFC 9110 13.1.1), est refusée en une ligne.
- M6 : un téléchargement coupé (réseau, Annuler, appli arrêtée) ne laisse aucun fichier.
  Le téléchargement écrit un fichier `.part`, renommé quand il est complet ; l'appli
  efface les fichiers `.part` à son démarrage.
- M7 : les cartes sont gardées dans le stockage propre de l'appli (iOS
  `Library/Application Support/maps`, Android plus tard `getFilesDir()/maps`) ; la page web
  garde pour l'instant le choix d'un fichier ; « Supprimer » retire le
  fichier ; la désinstallation les retire.
- M8 : la source est une adresse, un réglage de l'appli ; seules des requêtes de plages
  HTTP y vont, rien d'autre du motard. La source apprend la zone téléchargée, pas le
  trajet.
- M8b : Tor comme le nœud : réglage Tor du nœud activé → les requêtes passent par un Tor
  embarqué de B2 (`EmbeddedTor`, comme `b2-lists` et `b2-blossom`) ; son entrée SOCKS
  reste tant que l'appli tourne, Tor dort entre deux téléchargements ; jamais de repli
  direct. Réglage lu par `b2_app_core::api::Me::tor`.
- M9 : la ville est trouvée par le téléphone : iOS, CLGeocoder, qui envoie le nom tapé à
  Apple ; Android plus tard, `android.location.Geocoder` après `isPresent()` (sans
  géocodeur : une ligne, « Autour de moi » reste).
- M10 : l'attribution des métadonnées de la source (`attribution`) est toujours visible sur
  la carte (ODbL) ; sans attribution, le fichier est refusé.
- M11 : chaque erreur donne une ligne : pas de réseau, source injoignable, Tor
  injoignable, ville introuvable. La place est vérifiée avant : taille M4 + 10 % contre
  l'espace libre (`statvfs`) ; pas assez : une ligne, rien de téléchargé. Espace libre
  inconnu (`statvfs` échoue) : une ligne le dit ; le motard peut quand même télécharger.

## 3. Tailles

Mesurées sur l'archive d'exemple du dépôt PMTiles (centre de Florence, 5 × 5 km, zooms 0 à
15, 6,6 Mo) : environ 14 Ko par km² au zoom 14, 53 Ko au zoom 15. Majorants (tout aussi
dense que Florence) : rayon 25 km ≈ 45 Mo (zoom 14) / 180 Mo (zoom 15) ; 50 km ≈ 190 Mo /
720 Mo ; 100 km ≈ 750 Mo / 2,9 Go. D'où les rayons 25, 50, 100 km et le zoom 14 par
défaut. La taille exacte est affichée avant chaque téléchargement.

## 4. Parcours

- Usage : écrans 1 à 4.
- Mise à jour : le motard retélécharge une zone (« Supprimer », puis à nouveau) ;
  l'appli ne télécharge jamais seule.
- Fin de vie : « Supprimer », ou désinstaller l'appli.
- Démarrage : l'appli vérifie que chaque fichier gardé s'ouvre ; un fichier abîmé est dit
  en une ligne et peut être retiré.
