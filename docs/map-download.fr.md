<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Télécharger la carte dans l'appli

Le motard obtient la carte de la balade dans l'appli, avant le départ, par le réseau
mobile. Aucun fichier à fabriquer ni à choisir à la main. Ensuite la carte marche sans
réseau, et aucun serveur de cartes ne voit où roule le groupe (conception, § 6.10). Version
de référence en anglais : [`map-download.md`](map-download.md) ; les tableaux des sections
2 et 3 y sont les mêmes, avec les mêmes numéros.

## 1. Les écrans

1. Pas encore de carte : une ligne « Pas encore de carte », un bouton « Télécharger la
   carte ».
2. Choisir la zone : « Autour de moi » avec un rayon de 50, 100 ou 200 km (position GPS),
   ou une ville tapée par le motard. La zone est dessinée ; la taille est affichée avant
   le téléchargement.
3. Le téléchargement : une barre, les mégaoctets faits et restants ; « Annuler ». Il
   continue quand le motard quitte l'écran.
4. Les cartes du téléphone : nom, rayon, taille, date ; « Supprimer » ; « Télécharger une
   autre zone ». La carte à l'arrêt montre les zones gardées.

## 2. Exigences (M1 à M11)

- M1 : sans carte, l'écran à l'arrêt ne montre que la ligne et le bouton de l'écran 1.
- M2 : la zone est un carré qui contient le cercle du rayon, des zooms 0 au maximum de la
  source.
- M3 : seules les tuiles de la zone sont téléchargées (en-tête, répertoire racine,
  répertoires feuilles utiles, données) ; les plages distantes de moins de 64 Kio sont
  regroupées en une requête.
- M4 : la taille affichée avant est la somme des tuiles de la zone, lue dans les
  répertoires.
- M5 : le fichier écrit est une archive PMTiles v3 valide, groupée, avec les métadonnées
  de la source, les limites de la zone et « © OpenStreetMap ».
- M6 : un téléchargement coupé (réseau, Annuler, appli arrêtée) ne laisse aucun fichier.
- M7 : les cartes sont gardées dans le conteneur de l'appli ; « Supprimer » retire le
  fichier ; la désinstallation les retire.
- M8 : la source est une adresse, un réglage de l'appli ; seules des requêtes de plages
  HTTP y vont, rien d'autre du motard.
- M9 : la ville est trouvée par le téléphone (iOS : CLGeocoder).
- M10 : « © OpenStreetMap » est toujours visible sur la carte (ODbL).
- M11 : chaque erreur donne une ligne : pas de réseau, source injoignable, place
  insuffisante, ville introuvable.

## 3. Parcours

- Usage : écrans 1 à 4.
- Mise à jour : le motard retélécharge une zone (« Supprimer », puis à nouveau) ;
  l'appli ne télécharge jamais seule.
- Fin de vie : « Supprimer », ou désinstaller l'appli.
- Démarrage : l'appli vérifie que chaque fichier gardé s'ouvre ; un fichier abîmé est dit
  en une ligne et peut être retiré.
