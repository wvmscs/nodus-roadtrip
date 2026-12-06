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
| A13 | Une mise à jour garde l'identité et les groupes du nœud. | Deux nœuds : RT-13 (le programme du nœud redémarre sur son dossier). Android garde le stockage de l'application lors d'une mise à jour signée avec la même clé (référence ci-dessous). |

## 2. Logiciels tiers, à versions figées

| Logiciel | Version | Où elle est fixée | Référence |
| --- | --- | --- | --- |
| Bibliothèques B2 (`b2-app-node`, `b2-node`, `b2-web`) | commit nodus-retis `3ab31c52` | `node/Cargo.toml` | Les mêmes fonctions que `b2 run` et `b2 web --page` |
| Dépendances Rust du nœud | celles du verrou | `node/Cargo.lock` (`cargo --locked`) | |
| Cibles Rust `aarch64-linux-android`, `x86_64-linux-android` | le Rust de la machine (1.92 ou plus) | `tools/android-build.sh` | https://doc.rust-lang.org/rustc/platform-support/android.html |
| NDK Android | 27.2.12479018 (r27c) | `tools/android-build.sh` | https://developer.android.com/ndk/downloads/revision_history ; le NDK des applications B2 |
| Plugin Gradle Android | 8.7.0 | `apps/roadtrip-android/build.gradle.kts` | https://developer.android.com/build/releases/past-releases/agp-8-7-0-release-notes : Gradle 8.9 ou plus, JDK 17, niveau d'API 35 au plus |
| Plugin Gradle Kotlin | 2.0.20 | même fichier | |
| Gradle | 9.1.0 | `gradle/wrapper/gradle-wrapper.properties` | Au-dessus du minimum du plugin (8.9) ; les trois mêmes versions que le projet Android de dioxus-cli 0.7.10, qui construit l'application NodusRetis |
| androidx webkit, appcompat, media | 1.13.0, 1.7.1, 1.7.0 | `app/build.gradle.kts` | Ci-dessous |
| dioxus-cli (la page) | la version de `apps/roadtrip/Cargo.lock` | `tools/android-build.sh` | |
| Modèles Vosk | small-fr-0.22, small-en-us-0.15 | `tools/vosk-models.py` | |

Les options utilisées, et la page qui justifie chacune :

| Option | Où | Référence |
| --- | --- | --- |
| `minSdk 26`, `targetSdk 34` | `app/build.gradle.kts` | https://developer.android.com/guide/topics/manifest/uses-sdk-element ; 34 est sous le maximum du plugin (35) |
| Service de premier plan de types `location` et `microphone`, autorisations `FOREGROUND_SERVICE_LOCATION` et `FOREGROUND_SERVICE_MICROPHONE`, démarré seulement après l'autorisation d'exécution (A9) | `AndroidManifest.xml`, `RideService.kt` | https://developer.android.com/develop/background-work/services/fgs/service-types |
| Autorisations d'exécution de la position et du micro, demandées quand la page en a besoin | `MainActivity.kt` | https://developer.android.com/training/permissions/requesting ; https://developer.android.com/reference/android/webkit/WebChromeClient |
| Script avant les scripts de la page (`WebViewCompat.addDocumentStartJavaScript`, fonction `DOCUMENT_START_SCRIPT`) | `MainActivity.kt` | https://developer.android.com/reference/androidx/webkit/WebViewCompat |
| Session média pour les boutons du casque (A10) | `MainActivity.kt` | https://developer.android.com/media/legacy/media-buttons |
| Lecture à voix haute (`TextToSpeech`, requête `TTS_SERVICE`) (A11) | `MainActivity.kt`, `AndroidManifest.xml` | https://developer.android.com/reference/android/speech/tts/TextToSpeech ; https://developer.android.com/training/package-visibility |
| `usesCleartextTraffic` : la page est sur la boucle locale, en HTTP | `AndroidManifest.xml` | https://developer.android.com/guide/topics/manifest/application-element#usesCleartextTraffic |
| `versionCode` qui monte à chaque version, même clé de signature pour une mise à jour (A13) | `tools/android-build.sh` | https://developer.android.com/studio/publish/versioning ; https://developer.android.com/studio/publish/app-signing |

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

### Clé de signature et numéro de version

- Android installe une mise à jour par-dessus une application seulement si les deux sont
  signées avec la même clé, et si le nouveau `versionCode` est plus grand.
- Le `versionCode` est le nombre de commits de l'historique (`git rev-list --count
  HEAD`) : il monte à chaque commit de `main`. Aucun compteur n'est gardé nulle part.
- Les constructions d'essai (l'artefact du workflow) sont signées avec la clé d'essai de
  la machine de construction, donnée par son environnement (`ROADTRIP_KEYSTORE`) ; un
  téléphone qui a une construction d'essai n'accepte que des constructions d'essai en mise
  à jour.
- Une version publiée est signée par le propriétaire, avec la clé de l'éditeur, qu'il
  garde et sauvegarde. Cette clé n'est jamais sur une machine de construction.

### Mise à jour

Installer la nouvelle APK par-dessus l'ancienne (`adb install -r`, ou ouvrir le fichier),
avec la même clé. Le nœud garde son dossier (identité, groupes) ; la page est recopiée
depuis la nouvelle APK au démarrage suivant.

### Fin de vie

Désinstaller Roadtrip dans les réglages du téléphone. Android efface le stockage privé de
l'application : les clés du nœud, ses groupes et la page. Rien ne reste sur le téléphone.

## 4. Vérification au démarrage

Au démarrage, le nœud vérifie que la page a `index.html`, que son dossier est inscriptible
et que ses clés s'ouvrent ; si un point manque, il s'arrête et l'application affiche la
cause (A8).
