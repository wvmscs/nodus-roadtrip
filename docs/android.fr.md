<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Roadtrip pour Android : exigences et parcours

Version anglaise de référence : [`android.md`](android.md). Conception :
[`design.fr.md`](design.fr.md), section 7.

## 1. Exigences

Chaque exigence a un contrôle. « Deux nœuds » est `tests/two-nodes` avec `ROADTRIP_NODE`
(le nœud de l'application, construit pour un ordinateur) ; « Téléphone » est un contrôle
sur un téléphone Android.

| # | Exigence | Contrôle |
| --- | --- | --- |
| A1 | L'application emporte son propre nœud B2. Elle n'a besoin d'aucune autre application. | Téléphone : l'application ouvre sa page sur un téléphone sans NodusRetis. |
| A2 | Le nœud sert la page sur la boucle locale seulement, à un port choisi par le système, avec un code d'accès aléatoire de 128 bits. | Code : `node/src/lib.rs` écoute `127.0.0.1:0` et utilise `b2_web::random_code`. |
| A3 | La page s'ouvre sans code à taper. | Deux nœuds : RT-01 (la page est connectée avec le code de l'adresse). |
| A4 | Deux motards se voient à la bonne distance (± 0,1 km). | Deux nœuds : RT-01. |
| A5 | Voix de groupe, appel privé, texte lu en roulant, « Où sont les autres ? ». | Deux nœuds : RT-05 à RT-12. |
| A6 | La page n'a aucune erreur. | Deux nœuds : RT-04. |
| A7 | Le nœud démarre en moins de 10 s après le premier démarrage sur un téléphone. | Téléphone : temps entre le toucher de l'icône et la carte. |
| A8 | Si le nœud ne peut pas démarrer, l'application le dit en une phrase, avec la cause. | Code : `MainActivity.connect`, le message « Roadtrip n'a pas pu démarrer son nœud B2 ». |
| A9 | Le trajet continue écran verrouillé (position et voix). | Téléphone : écran verrouillé 5 min en roulant, l'autre motard voit encore la position. |
| A10 | Les boutons du casque arrivent à la page (parler, commande vocale). | Téléphone, avec un casque Bluetooth. |
| A11 | La voix du téléphone lit les textes en roulant. | Téléphone. |
| A12 | Une seule APK pour les téléphones (arm64-v8a) et les émulateurs (x86_64). | Construction : `tools/android-build.sh` copie les deux bibliothèques ; l'APK contient `lib/arm64-v8a` et `lib/x86_64`. |

## 2. Logiciels tiers, à versions figées

| Logiciel | Version | Où elle est fixée | Référence |
| --- | --- | --- | --- |
| Bibliothèques B2 (`b2-app-node`, `b2-node`, `b2-web`) | commit nodus-retis `3ab31c52` | `node/Cargo.toml` | Mêmes fonctions que `b2 run` et `b2 web --page` |
| Dépendances Rust du nœud | celles du verrou | `node/Cargo.lock` (`cargo --locked`) | |
| NDK Android | 27.2.12479018 (r27c) | `tools/android-build.sh` | Le NDK des applications B2 |
| Plugin Gradle Android, Kotlin | 8.7.0, 2.0.20 | `apps/roadtrip-android/build.gradle.kts` | Le projet Android de dioxus-cli 0.7.10, qui construit l'application NodusRetis |
| Gradle | 9.1.0 | `gradle/wrapper/gradle-wrapper.properties` | Même source |
| androidx webkit, appcompat, media | 1.13.0, 1.7.1, 1.7.0 | `app/build.gradle.kts` | |
| dioxus-cli (la page) | la version de `apps/roadtrip/Cargo.lock` | `tools/android-build.sh` | |
| Modèles Vosk | small-fr-0.22, small-en-us-0.15 | `tools/vosk-models.py` | |

## 3. Parcours

### Construction

1. Une machine avec : le SDK Android (`ANDROID_HOME`) et le NDK 27.2.12479018, un JDK 17
   (`JAVA_HOME`), rustup, dioxus-cli, un dépôt git de nodus-retis qui a le commit de
   `node/Cargo.toml` (`B2_SRC`), et une clé de signature (`ROADTRIP_KEYSTORE`,
   `ROADTRIP_KEYSTORE_PASS`, `ROADTRIP_KEY_ALIAS`).
2. `tools/android-build.sh <dossier>` donne `<dossier>/roadtrip.apk`, nommée
   « 0.1.0 <commit> (built <date>) ».

### Installation

1. Copier `roadtrip.apk` sur le téléphone et l'ouvrir, ou `adb install -r roadtrip.apk`.
2. Android demande d'autoriser l'installation de l'application : accepter.

### Usage

1. Ouvrir Roadtrip. Au premier démarrage, le nœud crée ses clés ; la carte s'ouvre.
2. Android demande la position, puis le micro, quand la page en a besoin.
3. Rejoindre le groupe du trajet (nom et mot de passe donnés par l'organisateur).

### Mise à jour

Installer la nouvelle APK par-dessus l'ancienne (`adb install -r`, ou ouvrir le fichier).
Le nœud garde son dossier (identité, groupes) ; la page est recopiée depuis la nouvelle
APK au démarrage suivant.

### Fin de vie

Désinstaller Roadtrip dans les réglages du téléphone. Android efface le stockage privé de
l'application : les clés du nœud, ses groupes et la page. Rien ne reste sur le téléphone.

## 4. Vérification au démarrage

Au démarrage, le nœud vérifie que la page a `index.html`, que son dossier est inscriptible
et que ses clés s'ouvrent ; si un point manque, il s'arrête et l'application affiche la
cause (A8).
