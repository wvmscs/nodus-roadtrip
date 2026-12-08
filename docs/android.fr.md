<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Roadtrip pour Android : exigences et parcours

Version anglaise de référence : [`android.md`](android.md). Conception :
[`design.fr.md`](design.fr.md), section 7.

## 0. Construction de l'application

L'application Android est construite comme l'application NodusRetis (`apps/b2-app` dans
nodus-retis) : une seule application Dioxus, `apps/roadtrip`, avec deux moteurs.

| | Page web | Application Android |
| --- | --- | --- |
| Construction | `dx bundle --platform web` (wasm) | `dx bundle --platform android`, fonction `mobile` : l'écran est du Rust natif, dans le processus de l'application ; la vue web ne fait qu'afficher (Dioxus) |
| Nœud B2 | le nœud de `b2 web`, par son API HTTP (`src/group/web.rs`) | le nœud propre à l'application, `b2_app_node::start`, appelé directement (`src/group/native.rs`, par le trait `Network` de `b2-app-core`, comme l'application NodusRetis) |
| Écoute | `b2 web` | **aucune** : ni port ni prise ; l'écran et le nœud sont dans un même processus |
| Carte (`map.js`, MapLibre, PMTiles) | appelée depuis le wasm | les mêmes fichiers, dans la vue web, appelés par l'écran natif par `document::eval` |
| Position | la géolocalisation du navigateur | la localisation d'Android (`LocationManager`, GPS), dans `android/MainActivity.kt`, par JNI |
| Capture et lecture de la voix | WebCodecs dans la page (`voice.js`) | `AudioRecord`, `MediaCodec` et `AudioTrack` d'Android, dans `android/MainActivity.kt`, par JNI |
| Commandes vocales (Vosk, modèle local) | Vosk dans un worker (`commands.js`, vosk-browser) | la bibliothèque Vosk pour Android, nourrie des échantillons du micro d'Android |
| Lecture à voix haute | `speechSynthesis` | `TextToSpeech` d'Android, par JNI |
| Boutons du casque | Media Session de la page | `MediaSession` d'Android |
| Trajet écran verrouillé | — | service de premier plan `RideService`, types `location` et `microphone` |

Le code Kotlin est propre à Roadtrip, dans `apps/roadtrip/android/` (donné à dx par
`Dioxus.toml`, comme l'application NodusRetis). Il suit les choix de l'application
NodusRetis (`B2System`, `B2Live`) sans copier son code. dx construit toute l'APK.

### Les modèles des commandes vocales

La bibliothèque Vosk pour Android lit un modèle dans un dossier : le modèle de la langue du
téléphone est copié une fois depuis les ressources de l'APK vers le stockage externe propre
à l'application (`getExternalFilesDir`, où écrit `StorageService.unpack`), au premier usage
d'une commande vocale, puis seulement après une mise à jour. Android retire le stockage
propre à l'application, interne et externe, à sa désinstallation (A15 ;
https://developer.android.com/training/data-storage/app-specific). Cela prend environ 50 Mo de stockage par langue et
quelques secondes, en arrière-plan : la carte s'affiche avant (A7), et une commande dite
pendant ce temps reçoit le son « pas prêt ». L'APK avec les deux modèles pèse environ
117 Mo (modèles 83 Mo, bibliothèques pour arm64-v8a et x86_64, page) ; la construction écrit sa taille.

### La voix sur les ondes

Les motards web et Android d'un même groupe s'entendent : tous envoient les mêmes trames.

| | Valeur | Web | Android |
| --- | --- | --- | --- |
| Codec | AAC-LC | `mp4a.40.2` (WebCodecs) | `audio/mp4a-latm`, `KEY_AAC_PROFILE = AACObjectLC` |
| Échantillonnage | 16 kHz, mono | `sampleRate: 16000, numberOfChannels: 1` | `KEY_SAMPLE_RATE 16000`, `KEY_CHANNEL_COUNT 1` |
| Débit | 16 kbit/s | `bitrate: 16000` | `KEY_BIT_RATE 16000` |
| Trame | 1024 échantillons (64 ms), AAC brut (sans ADTS) | un `EncodedAudioChunk` | un tampon de sortie de l'encodeur |
| Réglage du décodeur | l'AudioSpecificConfig de l'AAC-LC 16 kHz mono | `description` | `csd-0` |

## 1. Exigences

Chaque exigence a un contrôle.

- « Groupe natif » est `cargo test` de `src/group/native.rs` sur un ordinateur : deux
  nœuds dans un processus de test, par le même code que l'application. Les deux nœuds de
  test sont reliés par le transport direct sur la boucle locale : seul l'essai écoute ;
  l'application jamais (A2).
- « Deux nœuds » est `tests/two-nodes` : deux nœuds `b2` sur un ordinateur et la page web.
- « Téléphone » est un contrôle sur des téléphones Android, par Internet (relais Nostr,
  par Tor) : le seul contrôle du vrai chemin entre téléphones.

| # | Exigence | Contrôle |
| --- | --- | --- |
| A1 | L'application emporte son propre nœud B2. Elle n'a besoin d'aucune autre application. | Téléphone : l'application marche sur un téléphone sans NodusRetis. |
| A2 | L'application n'écoute nulle part : l'écran appelle le nœud dans son propre processus. | Code : pas de `b2-web` dans la construction Android ; `b2_app_node::start` avec `listen: None` et `connect` vide. |
| A3 | L'application s'ouvre sans code à taper. | Groupe natif : l'écran obtient l'utilisateur (`me`) sans connexion. |
| A4 | Deux motards se voient à la bonne distance (± 0,1 km). | Groupe natif : une position envoyée par un nœud arrive à l'autre. Tests de `roadtrip-core` : la distance. Téléphone. |
| A5 | Voix de groupe, appel privé, texte lu en roulant, « Où sont les autres ? ». | Groupe natif : trames de voix, signaux d'appel et textes vont d'un nœud à l'autre. Deux nœuds : RT-05 à RT-12 (la logique de l'écran, commune). Téléphone. |
| A6 | Les motards web et Android d'un même groupe s'entendent. | Code : les réglages du tableau « La voix sur les ondes » sont un seul jeu de constantes dans `roadtrip-core`, lu par `voice.js` et par `MainActivity.kt` ; un test de `roadtrip-core` vérifie l'AudioSpecificConfig contre elles. Téléphone avec une page web dans le même groupe. |
| A7 | La carte s'affiche en moins de 3 s après le toucher de l'icône, avant que le nœud soit prêt. Pendant que le nœud démarre (clés, Tor), l'application dit qu'elle l'attend. | Téléphone : temps jusqu'à la carte ; la ligne d'attente reste jusqu'à ce que le nœud réponde. |
| A8 | Si le nœud ne peut pas démarrer, l'application ouverte le dit en une ligne, avec la cause ; la carte reste. | Groupe natif : un dossier de nœud non inscriptible donne la ligne « Roadtrip n'a pas pu démarrer son nœud B2 : <cause> ». |
| A9 | Le trajet continue écran verrouillé (position et voix). | Téléphone : écran verrouillé 5 min en roulant ; l'autre motard voit encore la position et entend la voix. |
| A10 | Les boutons du casque arrivent à l'application (parler, commande vocale). | Téléphone, avec un casque Bluetooth. |
| A11 | La voix du téléphone lit les textes en roulant. | Téléphone. |
| A12 | Une seule APK pour les téléphones (arm64-v8a) et les émulateurs (x86_64), qui se charge sur les téléphones à pages de 16 Ko. | Construction : la bibliothèque Rust est liée avec `-z max-page-size=16384` (le NDK r27 n'aligne pas sur 16 Ko par défaut ; r28 le fait). Le projet Gradle ne garde que ces deux ABI (`ndk.abiFilters`). `tools/android-build.sh` liste ensuite `lib/arm64-v8a` et `lib/x86_64` dans l'APK, refuse toute autre ABI, vérifie que chaque `.so` a des segments LOAD alignés sur 16 Ko (`readelf -l`), et que l'APK les garde alignées sur 16 Ko (`zipalign -c -P 16 -v 4`). |
| A13 | Une mise à jour garde l'identité et les groupes du nœud. | Groupe natif : un nœud redémarré sur son dossier a la même identité et les mêmes groupes. Android garde le stockage de l'application lors d'une mise à jour signée avec la même clé (section 2). |
| A14 | Une autorisation refusée (position ou micro) donne une ligne qui dit ce qui ne marche pas ; le reste marche. | Téléphone : refuser chaque autorisation tour à tour. |
| A15 | La désinstallation ne laisse rien du motard sur le téléphone : identité, groupes, régions de carte, journal de métrologie. | Téléphone : après désinstallation, les dossiers de l'application ont disparu (Android efface le stockage privé de l'application ; section 2). Code : rien n'est écrit hors du stockage privé de l'application. |

## 2. Logiciels tiers, à versions figées

| Logiciel | Version | Où elle est fixée | Référence |
| --- | --- | --- | --- |
| Bibliothèques B2 (`b2-app-node`, `b2-app-core`) | commit nodus-retis `3ab31c52` | `apps/roadtrip/Cargo.toml` (git, `rev`) | Les mêmes fonctions que l'application NodusRetis (`own_node`, trait `Network`) |
| Dépendances Rust | celles du verrou | `apps/roadtrip/Cargo.lock` (`--locked`) | |
| dioxus, dioxus-cli | 0.7.10 (le verrou) ; dx 0.7.10 | `apps/roadtrip/Cargo.lock`, `tools/android-build.sh` (vérifie dx de la version du verrou) | https://dioxuslabs.com/learn/0.7/ |
| Projet Android de dx (plugin Gradle Android, Kotlin, Gradle) | 8.7.0, 2.0.20, 9.1.0 | fait par dioxus-cli 0.7.10 | https://developer.android.com/build/releases/past-releases/agp-8-7-0-release-notes : Gradle 8.9 ou plus, JDK 17, niveau d'API 35 au plus |
| build-tools Android (zipalign, apksigner) | 35.0.0 (la première avec `zipalign -P`) | `tools/android-build.sh` (installées par le sdkmanager du SDK si absentes) | https://developer.android.com/tools/releases/build-tools |
| NDK Android | 27.2.12479018 (r27c) | `tools/android-build.sh` | https://developer.android.com/ndk/downloads/revision_history |
| Vosk pour Android | `com.alphacephei:vosk-android` 0.3.75, avec JNA 5.18.1 (Apache-2.0) | dépendance Gradle de `android/` | https://alphacephei.com/vosk/android ; ses `.so` sont alignées sur 16 Ko (A12) |
| Modèles Vosk | small-fr-0.22 (zip 42 Mo), small-en-us-0.15 (zip 41 Mo), depuis https://alphacephei.com/vosk/models | `tools/vosk-models.py`, avec la SHA-256 de chaque zip, vérifiée à chaque usage | Les mêmes fichiers de modèle que le web ; le web les reçoit en `.tar.gz` (vosk-browser), Android dans les ressources de l'APK |

Les fonctions d'Android utilisées, et la page qui justifie chacune :

| Fonction | Où | Référence |
| --- | --- | --- |
| `minSdk 26`, `targetSdk 34` | `Dioxus.toml` / dx | https://developer.android.com/guide/topics/manifest/uses-sdk-element |
| Service de premier plan de types `location` et `microphone` ; autorisations `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_LOCATION`, `FOREGROUND_SERVICE_MICROPHONE` (exigées depuis Android 14) ; démarré seulement une fois l'autorisation d'exécution accordée (A9) | `android/AndroidManifest.xml`, `RideService` | https://developer.android.com/develop/background-work/services/fgs/service-types |
| Autorisations d'exécution `ACCESS_FINE_LOCATION`, `RECORD_AUDIO`, `POST_NOTIFICATIONS` ; un refus est gardé et dit (A14) | `android/MainActivity.kt` | https://developer.android.com/training/permissions/requesting |
| Position : `LocationManager.requestLocationUpdates`, fournisseur `GPS_PROVIDER` | `android/MainActivity.kt` | https://developer.android.com/reference/android/location/LocationManager |
| Capture : `AudioRecord`, 16 kHz, mono, PCM 16 bits | `android/MainActivity.kt` | https://developer.android.com/reference/android/media/AudioRecord |
| Encodeur et décodeur AAC-LC : `MediaCodec`, `audio/mp4a-latm`, `KEY_AAC_PROFILE`, `csd-0` | `android/MainActivity.kt` | https://developer.android.com/reference/android/media/MediaCodec ; https://developer.android.com/reference/android/media/MediaFormat#KEY_AAC_PROFILE ; https://developer.android.com/media/platform/supported-formats (AAC LC, encodeur et décodeur) |
| Lecture : `AudioTrack`, 16 kHz, mono | `android/MainActivity.kt` | https://developer.android.com/reference/android/media/AudioTrack |
| Vosk : `Model`, `Recognizer` avec une grammaire, `acceptWaveForm` | `android/MainActivity.kt` | https://alphacephei.com/vosk/android ; https://github.com/alphacep/vosk-api/tree/master/android |
| Lecture à voix haute : `TextToSpeech`, requête `TTS_SERVICE` | `android/MainActivity.kt`, manifeste | https://developer.android.com/reference/android/speech/tts/TextToSpeech ; https://developer.android.com/training/package-visibility |
| Boutons du casque : `MediaSession` | `android/MainActivity.kt` | https://developer.android.com/media/legacy/media-buttons |
| `versionCode` qui monte à chaque version ; même clé de signature pour une mise à jour (A13) | `tools/android-build.sh` | https://developer.android.com/studio/publish/versioning ; https://developer.android.com/studio/publish/app-signing |
| Stockage privé effacé à la désinstallation (A15) | — | https://developer.android.com/training/data-storage/app-specific |
| Seulement les ABI arm64-v8a et x86_64 (A12) | `tools/android-build.sh` (`ndk { abiFilters }` dans le projet Gradle) | https://developer.android.com/ndk/guides/abis#gc |
| Pages de 16 Ko (A12) | `tools/android-build.sh` | https://developer.android.com/guide/practices/page-sizes |

## 3. Parcours

### Construction

1. Une machine avec : le SDK Android (`ANDROID_HOME`) et le NDK 27.2.12479018, un JDK 17
   (`JAVA_HOME`), rustup, dioxus-cli du verrou, un dépôt git de nodus-retis qui a le
   commit de `apps/roadtrip/Cargo.toml` (`B2_SRC`), et une clé de signature
   (`ROADTRIP_KEYSTORE`, `ROADTRIP_KEYSTORE_PASS`, `ROADTRIP_KEY_ALIAS`).
2. `tools/android-build.sh <dossier>` donne `<dossier>/roadtrip.apk`, nommée
   « 0.1.0 <commit> (built <date>) », après les vérifications de A12. Il lance dx par
   `tools/with-b2.sh`, qui donne à la construction les bibliothèques B2 de `B2_SRC`.
3. `tools/with-b2.sh cargo test --locked` est la vérification « Groupe natif ».

### Installation

1. Copier `roadtrip.apk` sur le téléphone et l'ouvrir, ou `adb install -r roadtrip.apk`.
2. Android demande d'autoriser l'installation de l'application : accepter.

### Usage

1. Ouvrir Roadtrip. La carte s'affiche ; au premier démarrage, le nœud crée ses clés, et
   l'application dit qu'elle attend le nœud jusqu'à ce qu'il réponde.
2. Android demande la position, puis le micro, quand l'application en a besoin. Un refus
   est dit en une ligne ; le reste marche.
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
- Une construction d'une branche peut avoir un `versionCode` plus petit que la version
  installée : Android refuse alors de l'installer par-dessus. L'essai installe une
  construction de branche après avoir désinstallé l'application (`adb uninstall
  org.nodusretis.roadtrip`, ce qui efface le nœud d'essai) ; un motard n'installe que des
  constructions de `main`.
- Une version publiée est signée par l'éditeur, avec sa clé, qu'il garde et sauvegarde.
  Cette clé n'est jamais sur une machine de construction.

### Mise à jour

Installer la nouvelle APK par-dessus l'ancienne (`adb install -r`, ou ouvrir le fichier),
avec la même clé. Le nœud garde son dossier (identité, groupes).

### Fin de vie

Désinstaller Roadtrip dans les réglages du téléphone. Android efface le stockage privé de
l'application : les clés du nœud, ses groupes, les régions de carte et le journal de
métrologie. Rien ne reste sur le téléphone.

## 4. Vérification au démarrage

Au démarrage, l'application affiche tout de suite la carte, puis démarre le nœud : elle
vérifie que son dossier est inscriptible et que ses clés s'ouvrent. Si un point manque,
l'application garde la carte et dit la cause en une ligne (A8). Elle vérifie chaque
autorisation avant d'utiliser la fonction, et dit un refus en une ligne (A14).
