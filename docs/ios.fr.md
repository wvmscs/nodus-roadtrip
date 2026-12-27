<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Roadtrip pour iOS : exigences et parcours

Version anglaise de référence : [`ios.md`](ios.md). Conception : [`design.fr.md`](design.fr.md),
section 7. Android : [`android.fr.md`](android.fr.md) ; ce document ne donne que ce qui
change.

## 0. Comment l'appli est faite

L'appli iOS est faite comme l'appli NodusRetis sur iOS (`apps/b2-app` et
`crates/b2-ios-services` dans nodus-retis) : la même appli Dioxus que sur Android,
`apps/roadtrip`, fonction `mobile`, construite par `dx bundle --platform ios`. L'écran et
le nœud sont le même code Rust que sur Android (`src/group/native.rs`,
`src/device/native.rs`) ; seuls les services du téléphone changent. Sur iOS, ce sont les
frameworks d'Apple qui font le travail, appelés depuis Rust par `objc2`, comme
`b2-ios-services` le fait pour NodusRetis.

| | Android | iOS |
| --- | --- | --- |
| Nœud B2 | le nœud propre de l'appli, `b2_app_node::start` | le même |
| Écoute | aucune | aucune |
| Carte | `map.js` (MapLibre, PMTiles) dans la vue web, par `document::eval` ; la zone téléchargée dans l'appli ([`map-download.fr.md`](map-download.fr.md)) | la carte d'Apple (MapKit, `MKMapView`), en ligne, posée sur la zone de carte de la vue web (section 1, I16 à I19) |
| Services du téléphone | le Kotlin de Roadtrip (`android/MainActivity.kt`), par JNI | la crate de Roadtrip `crates/roadtrip-ios` (Rust, `objc2`), appelée directement |
| Position | `LocationManager`, fournisseur GPS | `CLLocationManager` (Core Location) |
| Prise de voix | `AudioRecord` et `MediaCodec` (encodeur AAC-LC) | `AVAudioEngine` (entrée) et `AVAudioConverter` (encodeur AAC-LC) |
| Lecture de la voix | `MediaCodec` (décodeur) et `AudioTrack` | `AVAudioConverter` (décodeur) et `AVAudioPlayerNode` |
| Casque Bluetooth | route SCO d'`AudioManager` | la session audio (`AVAudioSession`), catégorie lecture et enregistrement, option Bluetooth (HFP) |
| Commandes vocales | Vosk, modèle dans l'APK | la reconnaissance vocale d'Apple sur l'appareil (`SFSpeechRecognizer`, `requiresOnDeviceRecognition`) : la voix ne quitte pas le téléphone, aucun modèle dans l'appli |
| Lecture à voix haute | `TextToSpeech` | `AVSpeechSynthesizer` |
| Boutons du casque | `MediaSession` | `MPRemoteCommandCenter` (Media Player) |
| Trajet écran verrouillé | service de premier plan `RideService` | modes d'arrière-plan `location` et `audio` |

Pourquoi pas les services de `b2-ios-services` : ils jouent la voix sur le haut-parleur,
comme un talkie-walkie (`play.rs`, son README), et ne l'envoient pas vers un casque
Bluetooth ; Roadtrip a besoin du casque (I10). Comme sur Android, où Roadtrip a son propre
Kotlin à côté de celui de l'appli NodusRetis, Roadtrip a son propre code pour les services
du téléphone. La voix sur les ondes est la même que sur Android et sur le web (A6) :
AAC-LC, 16 kHz, mono, 16 kbit/s, trames de 1024 échantillons, depuis
`roadtrip_core::voice::air`.

Pourquoi pas Vosk : Vosk ne publie pas de bibliothèque pour iOS à une version fixe. Son
site donne des constructions pour Android, Linux, Windows et macOS ; la bibliothèque iOS
est donnée par ses auteurs sur demande (le README de react-native-vosk,
https://github.com/riderodd/react-native-vosk, dit d'écrire à contact@alphacephei.com ; ce
paquet porte une copie de `libvosk.xcframework` sans version). La reconnaissance vocale
d'Apple, sur l'appareil seulement, écoute la voix à la place.

La reconnaissance d'Apple n'est pas limitée à une grammaire : `contextualStrings` (les
phrases de `roadtrip_core::command::grammar`) les rend seulement plus probables. La
transcription passe donc d'abord par `roadtrip_core::command::closest` : la phrase de la
grammaire la plus proche de ce qui a été entendu (la même ressemblance que `resolve`, au
moins 0,7), ou rien, qui est le « pas compris » du `[unk]` de Vosk. Seule une phrase de
la grammaire va ensuite à `parse` et `resolve`, comme sur Android et sur le web. Quand le
téléphone ne sait pas reconnaître la langue sur l'appareil, l'appli dit que les commandes
vocales ne sont pas disponibles ; elle n'envoie jamais la voix à un serveur.

## 1. Exigences

Les exigences d'Android (A1 à A15, [`android.fr.md`](android.fr.md) section 1)
s'appliquent, avec « iPhone » pour « téléphone ». « Groupe natif » est le même
`cargo test` sur un ordinateur. « Contrôle Apple » est `cargo check` et `cargo clippy` de
`crates/roadtrip-ios` pour `aarch64-apple-ios` sous Linux, sans le SDK d'Apple (rien n'est
lié). « iPhone » est un contrôle sur un iPhone, par Internet.

| # | Exigence | Contrôle |
| --- | --- | --- |
| I1 | L'appli porte son propre nœud B2. Elle n'a besoin d'aucune autre appli. | iPhone : l'appli marche sans NodusRetis. |
| I2 | L'appli n'écoute nulle part. | Code : comme A2. |
| I3 | Les motards web, Android et iOS d'un groupe s'entendent. | Code : l'encodeur et le décodeur de `roadtrip-ios` lisent `roadtrip_core::voice::air` (format, fréquence, canaux, débit, trame, AudioSpecificConfig). iPhone avec un téléphone Android ou une page web dans le même groupe. |
| I4 | La carte s'affiche moins de 3 s après le toucher de l'icône, avant que le nœud réponde. | iPhone. |
| I5 | Quand le nœud ne peut pas démarrer, l'appli le dit en une ligne, avec la cause ; la carte reste. | Groupe natif (comme A8). |
| I6 | Le dossier du nœud est dans le stockage propre de l'appli (`Library/Application Support`), gardé par une mise à jour, effacé par iOS à la désinstallation. | Code : `app_dir()` sur iOS. iPhone : mise à jour, puis désinstallation. |
| I7 | Le trajet continue écran verrouillé : position et voix. | Code : `UIBackgroundModes` `location` et `audio` ; `allowsBackgroundLocationUpdates`. iPhone : écran verrouillé 5 min en roulant. |
| I8 | Une autorisation refusée (position, micro, reconnaissance vocale) donne une ligne qui dit ce qui ne marche pas ; le reste marche. iOS pose chaque question dans la langue du téléphone : en anglais par défaut (`[ios.plist]` de `Dioxus.toml`), en français par `apps/roadtrip/ios/fr.lproj/InfoPlist.strings` (mécanisme d'Apple, section 2). | iPhone : refuser chacune à son tour ; les questions en anglais, puis en français. |
| I9 | La voix du téléphone lit les textes en roulant. | iPhone. |
| I10 | La voix passe par un casque Bluetooth quand il y en a un (micro et écouteurs) ; sinon le haut-parleur. | iPhone, avec un casque Bluetooth. |
| I11 | Les boutons du casque arrivent à l'appli (parler, commande vocale). | iPhone, avec un casque Bluetooth. |
| I12 | Les commandes vocales sont reconnues sur le téléphone seulement, et seules les phrases de la grammaire donnent une commande. | Code : `requiresOnDeviceRecognition = true` ; aucune reconnaissance quand `supportsOnDeviceRecognition` est faux. Tests `roadtrip-core` de `closest` : une phrase de la grammaire dite avec d'autres mots autour donne la phrase ; une phrase hors grammaire ne donne rien. |
| I13 | L'appli marche sur iOS 15 et plus récent (l'appareil le plus ancien : un iPad sous iPadOS 15). | Construction : `deployment_target = "15.0"` dans `Dioxus.toml`, seul endroit ; dx 0.7.10 ne s'en sert que pour les widgets, donc `tools/ios-build.sh` l'écrit en `MinimumOSVersion` dans l'`Info.plist` de l'appli, le vérifie et l'affiche. Code : chaque fonction d'Apple utilisée est dans le tableau de la section 2 avec la première version d'iOS qui l'a, toutes 15 ou plus anciennes (d'après les pages d'Apple) ; `objc2` envoie les messages à l'exécution, donc ni le compilateur ni le contrôle Apple ne voient un appel plus récent. iPad sous iPadOS 15. |
| I14 | Le code des services compile pour iOS sans avertissement. | Contrôle Apple. |
| I15 | La désinstallation ne laisse rien du motard sur le téléphone. | iPhone (comme A15) : iOS efface le conteneur de l'appli. |
| I16 | La carte à l'arrêt est la carte d'Apple (MapKit, `MKMapView`), en ligne ; rien n'est téléchargé. Sans réseau, MapKit montre ce qu'il a gardé, ou une grille vide ; le reste de l'appli marche. Apple voit les zones affichées : sur iOS, cela remplace les points 2 et 3 du § 6.10 de la conception. MapKit ne passe pas par Tor : Tor activé, la carte est une liaison directe vers Apple, qui voit l'adresse IP du téléphone. Le propriétaire l'accepte : la carte passe sans Tor, le reste de B2 continue par Tor. | Code : pas de MapLibre, pas d'écran de téléchargement sur iOS. Construction : `tools/ios-build.sh` vérifie que `otool -L` de l'exécutable liste `MapKit.framework` (`MKMapView` est appelé par son nom), sinon FAILED. iPhone : carte avec le réseau mobile ; mode avion : l'appli marche. |
| I17 | La carte montre ce que montre `map.js`, à partir de la même `View` : le motard, les membres avec leur nom, le point de ralliement avec son nom. La première position du motard centre la carte une fois (20 km de large) ; ensuite la carte reste où le motard l'a mise. | Code : une seule `View`, envoyée en JSON à `roadtrip-ios`, comme à `map.js`. iPhone : convoi de démo. |
| I18 | La carte couvre exactement la zone de carte de l'écran à l'arrêt et la suit : page défilée, téléphone tourné, clavier ouvert, liste du groupe ouverte. Elle part avec l'écran à l'arrêt. Position : la vue carte est une sous-vue de la vue de défilement de la vue web, donc elle défile avec la page sans message ; son cadre, dans le contenu de la vue de défilement, est `x = rect.left + scrollX`, `y = rect.top + scrollY`, `width`, `height` (`rect` = `getBoundingClientRect()` de `#map`), avec le zoom de la page à 1 et le contenu en pixels CSS = points. `adjustedContentInset` ne déplace pas les coordonnées du contenu ; il permet seulement au contenu de défiler sous les barres, donc il n'est pas ajouté. La page renvoie le cadre à chaque changement du `ResizeObserver` et à chaque `resize` (rotation, clavier). | Code : la formule dans une fonction, avec un test. iPhone : les bords de la carte sur les bords de la zone à 1 point près (capture), après défilement, après rotation, clavier ouvert (champ ville du groupe). |
| I19 | Le nom d'Apple et le lien « Légal » de MapKit restent visibles. | Code : rien ne couvre le bas de la vue carte. iPhone. |
| I20 | Une vue native couvre le HTML qu'elle recouvre : sur iOS, aucun élément de la page ne s'affiche par-dessus la zone de la carte. | Code : un test lit `public/style.css` : pas de `position: fixed` ni `absolute` hors des repères de `map.js` (inutilisés sur iOS). iPhone : ouvrir chaque liste et réglage de l'écran à l'arrêt. |
| I21 | `roadtrip-ios` trouve la vue web de dioxus : les fenêtres de `UIApplication.connectedScenes` (iOS 13), puis leurs vues, en profondeur, jusqu'à la première `WKWebView`. dioxus-desktop 0.7.10 la construit avec wry 0.53.5 `WebViewBuilder::build(&window)` (`src/webview.rs` l. 488), et wry l'ajoute à la vue de la fenêtre (`src/wkwebview/mod.rs` l. 654, `ns_view.addSubview(&webview)`). Introuvable (autre dioxus) : une ligne « carte indisponible : vue web introuvable », le reste marche (auto-contrôle, section 4). | Code : la recherche dans une fonction. iPhone. |

## 2. Logiciels tiers, à versions figées

Les versions du tableau d'Android qui ne sont pas propres à Android (bibliothèques B2,
dépendances Rust, dioxus) s'appliquent. En plus :

| Logiciel | Version | Où elle est fixée | Référence |
| --- | --- | --- | --- |
| Xcode, SDK iOS | le Xcode du propriétaire (la construction écrit sa version) | le Mac du propriétaire | https://developer.apple.com/documentation/xcode-release-notes |
| `objc2` et ses crates de frameworks | 0.6 / 0.3, verrouillées | `crates/roadtrip-ios/Cargo.toml`, `apps/roadtrip/Cargo.lock` | https://docs.rs/objc2 ; les mêmes que `b2-ios-services` |
| `libc`, `mio` | 0.2.189, 1.2.4 (verrouillées) | `apps/roadtrip/Cargo.lock` | `sysinfo` 0.38 (par Arti) appelle `proc_pidinfo` sur iOS, que `libc` 0.2.190 a réservé à macOS ; `mio` 1.2.5 demande `libc` 0.2.190. La construction iOS de l'appli NodusRetis met les mêmes versions avant chaque construction (`cargo update --precise`) ; ici le fichier de verrouillage de l'appli est dans le dépôt, donc elles y sont, pour toutes les cibles |

Les fonctions d'Apple utilisées, la première version d'iOS qui a chacune, et la page qui
la justifie : voir le tableau de la section 2 d'[`ios.md`](ios.md) (mêmes lignes). L'option
Bluetooth de la session audio : iOS 26 renomme `allowBluetooth` en `allowBluetoothHFP` et
garde l'ancien nom, déprécié ; les deux sont le bit 0x4 (`objc2-avf-audio` 0.3.2). Le code
emploie `AllowBluetoothHFP` : le bit envoyé à iOS est le même sur iOS 15 ; clippy
(`-D warnings`) refuse le nom déprécié.

## 3. Parcours

### Construction et installation (sur le Mac du propriétaire seulement)

Le SDK d'Apple et l'identité de signature du propriétaire ne sont que sur son Mac. Rien
n'y est construit sans son accord.

1. Une fois : Xcode, `rustup target add aarch64-apple-ios`, dioxus-cli du fichier de
   verrouillage, un dépôt git de nodus-retis qui a le commit de `apps/roadtrip/Cargo.toml`
   (`B2_SRC`), et un profil de développement pour l'identifiant `org.nodusretis.roadtrip`
   (ou un profil joker), avec les appareils dedans (`ROADTRIP_IOS_PROFILE`, par défaut
   `~/.config/b2/Roadtrip_Dev.mobileprovision`).
2. `tools/ios-build.sh --check` liste ce qui manque, avec la correction, sans rien
   construire.
3. `tools/ios-build.sh` (les étapes d'`app-ios-device.sh` de NodusRetis) construit l'appli, la versionne
   (`CFBundleShortVersionString` 0.1.0, `CFBundleVersion` le nombre de commits), la signe
   avec le profil, l'installe sur les iPhone et iPad branchés (déverrouillés) et la lance.

### Usage

1. Ouvrir Roadtrip. L'appli dit qu'elle attend son nœud. À l'arrêt, la carte d'Apple
   s'affiche (avec le réseau mobile).
2. iOS demande la position, le micro et la reconnaissance vocale quand l'appli en a
   besoin. Un refus est dit en une ligne ; le reste marche.
3. Rejoindre le groupe de la sortie (nom et mot de passe donnés par l'organisateur).

### Mise à jour

`tools/ios-build.sh` à nouveau : la nouvelle appli remplace l'ancienne ; le conteneur
(nœud, groupes) reste.

### Fin de vie

Supprimer Roadtrip de l'écran d'accueil. iOS efface le conteneur de l'appli : les clés du
nœud, ses groupes et le journal de métrologie ; le cache de MapKit part avec.

## 4. Auto-contrôle au démarrage

Comme sur Android (section 4 d'[`android.fr.md`](android.fr.md)). En plus, avant une
commande vocale, l'appli vérifie que le téléphone reconnaît la langue sur l'appareil (I12) ;
à l'ouverture de l'écran à l'arrêt, elle vérifie qu'elle trouve la vue web (I21).
