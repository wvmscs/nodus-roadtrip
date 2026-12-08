# roadtrip (l'application)

NodusRetis Roadtrip : une application Dioxus à deux moteurs, comme l'application
NodusRetis. La page web (servie par `b2 web` du nœud de l'utilisateur) et les applications
Android et iOS, qui embarquent leur propre nœud B2 et utilisent les services du téléphone
(docs/android.fr.md, docs/ios.fr.md). Les règles sont dans
[`roadtrip-core`](../../crates/roadtrip-core) ; ici, les écrans et les services de
l'appareil. Conception : [`docs/design.fr.md`](../../docs/design.fr.md).

English version: [`README.md`](README.md).

## Ce qu'elle fait

- **Accueil** : l'application dit pourquoi elle a besoin de la position (mode route
  au-dessus de 10 km/h, guidage), que la position reste sur l'appareil et ne va qu'aux
  membres du groupe. Ensuite le navigateur demande l'accord. Une démo démarre sans GPS.
- **Écran de conduite** (son seulement) : le mode, la vitesse et un grand bouton « Où sont
  les autres ? », qui lit le guidage à voix haute. Rien à lire ni à taper.
- **Écran à l'arrêt** : la carte hors ligne, le groupe avec le guidage vers chaque membre
  (et l'âge de sa position), « Rendez-vous ici », « Masquer ma position », et le mode :
  automatique, en route ou à l'arrêt.
- **Passager** : garde l'écran à l'arrêt en roulant.
- **Carte hors ligne** : l'utilisateur choisit le fichier de la région (`.pmtiles`,
  couches du fond Protomaps) avant le départ. Le navigateur le garde ; la carte marche
  ensuite sans réseau et ne demande rien à un serveur de cartes. Pas encore de noms sur la
  carte : il faut des polices, absentes du fichier de région.
- **Démo** : un convoi de trois motards sur un trajet synthétique, depuis la dernière
  position (ou Annecy). Chaque motard simulé applique les règles de `roadtrip-core` et
  donne ses données à cet appareil, comme B2 les transporte dans le groupe.

- **Groupe B2** : quand `b2 web` du nœud B2 de l'utilisateur sert la page, l'utilisateur
  se connecte avec le code d'accès de `b2 web` ; l'application Android s'ouvre sur son
  propre nœud, sans code. L'utilisateur rejoint le groupe de la sortie (nom et mot de
  passe donnés par l'organisateur) ou choisit un canal du nœud comme groupe.
  L'application donne alors ses données au groupe (position, « position masquée », point
  de rendez-vous), comme données de l'application `org.nodusretis.roadtrip`, et reçoit les
  données des autres membres. B2 les chiffre pour les membres du groupe. La démo ne
  partage rien.

- **Voix de groupe** : avec un groupe, le motard parle au groupe en alternat (il maintient
  le gros bouton, ou appuie une fois sur le bouton du casque pour ouvrir et une fois pour
  fermer) ou en interphone ouvert (le micro envoie quand le motard parle). Un son court dit
  que le micro s'ouvre et se ferme. La voix des autres se joue à mesure qu'elle arrive.
  C'est la voix en direct de B2 dans le groupe (AAC-LC 16 kHz mono, trames de 64 ms, le
  format des applis bitchat) ; B2 la chiffre pour les membres. Le système choisit
  l'appareil audio : le casque Bluetooth quand il est connecté ; son nom s'affiche sous le
  bouton.
- **Textes en route** : un texte du groupe donne un son court, ou il est lu à voix haute
  (réglage). Il attend dans les messages, affichés à l'arrêt ; « Lire les messages » lit
  ceux qui ne sont pas lus.
- **Réglages** (écran à l'arrêt) : alternat ou interphone ouvert ; un son ou lu à voix
  haute. Gardés sur l'appareil.

Pour envoyer la voix, le navigateur doit encoder l'AAC (WebCodecs) : Safari et Chrome sur
macOS, iOS et Android le font. Sinon, le motard entend les autres et l'appli le dit.

- **Échange privé** : « Appeler » un membre du groupe. Le membre entend « … appelle » et
  répond avec « Répondre » ou le bouton du casque. Pendant l'échange, la voix va à ce
  membre seulement (voix en direct de B2 vers un membre, chiffrée de bout en bout), et le
  groupe est atténué (réglage). « Retour au groupe », ou la fin par l'autre membre,
  ramène au groupe avec son propre son. Un appel que personne ne prend s'arrête après
  30 s (réglage).

- **Commandes vocales** : « Commande vocale » (bouton), ou le bouton « piste suivante »
  du casque : un son court, puis l'application écoute 5 s. « Où sont les autres », « lis
  les messages », « privé <nom> », « répondre », « retour au groupe », « silence »,
  « masquer ma position » ; en français ou en anglais, comme l'application. La
  reconnaissance se fait sur l'appareil (Vosk en WebAssembly) : aucun son ne quitte le
  téléphone. Elle ne connaît que les phrases des commandes et les noms du groupe. Le
  modèle de la langue (environ 40 Mo) vient du nœud la première fois ; le navigateur le
  garde. Un seul groupe par trajet pour l'instant : « groupe <nom> » le dit. Le bouton du
  casque ne peut pas être maintenu dans un navigateur : les commandes sont sur un autre
  bouton que la voix.

Sur Android, le téléphone fait le travail : la position (LocationManager), la voix
(AudioRecord et le codec AAC de MediaCodec), la lecture à voix haute (TextToSpeech), les
commandes vocales (Vosk pour Android), les boutons du casque (MediaSession), et un service
de premier plan garde le trajet actif écran verrouillé. La carte est la même que sur le
web.

Sur iOS, les frameworks d'Apple font le même travail, appelés depuis Rust par
[`roadtrip-ios`](../../crates/roadtrip-ios) : la position (Core Location), la voix
(AVAudioEngine et le codec AAC d'AVAudioConverter, casque Bluetooth par le profil d'appel),
la lecture à voix haute (AVSpeechSynthesizer), les commandes vocales (la reconnaissance
vocale du téléphone, sur le téléphone seulement), les boutons du casque
(MPRemoteCommandCenter) ; les modes d'arrière-plan « audio » et « location » gardent le
trajet actif écran verrouillé.

## Construire et essayer

Le verrou de l'application nomme les bibliothèques B2 : toute construction passe par
`tools/with-b2.sh`, avec `B2_SRC`, un dépôt nodus-retis qui a leur commit.


```sh
cargo install dioxus-cli --version 0.7.10 --locked
export B2_SRC=<un dépôt nodus-retis>
tools/with-b2.sh dx build --platform web --release --locked   # apps/roadtrip/target/dx/roadtrip/release/web/public
tools/with-b2.sh cargo test --locked                          # « Groupe natif » : deux nœuds, par le code de l'application Android
tools/android-build.sh <dossier>                              # l'APK Android (docs/android.fr.md)
tools/ios-build.sh                                            # sur un Mac : l'application iOS, signée et installée (docs/ios.fr.md)
```

Les modèles de parole ne sont pas dans le dépôt : les mettre dans l'application avant la
construction.

```sh
python3 tools/vosk-models.py     # depuis la racine du dépôt ; une fois, environ 80 Mo
```

Avec un groupe B2 : le nœud de l'utilisateur sert l'application construite avec `b2 web`.

```sh
b2 web --page apps/roadtrip/target/dx/roadtrip/release/web/public
```

Le navigateur ne donne la position qu'à une page servie en HTTPS, ou depuis `localhost`.

## Fichiers

| Fichier | Contenu |
| --- | --- |
| `src/app.rs` | Les écrans |
| `src/device/` | Les services de l'appareil : horloge, langue, GPS, voix, stockage, carte ; `web.rs` ceux du navigateur, `native.rs` ceux du téléphone (par JNI sur Android, `roadtrip-ios` sur iOS) |
| `src/group/` | Le lien avec le groupe B2 ; `web.rs` par l'API HTTP de `b2 web`, `native.rs` le nœud propre de l'application (et l'essai « Groupe natif ») |
| `android/` | L'activité Android avec les services du téléphone (`MainActivity.kt`), le manifeste, les règles de réduction |
| `src/demo.rs` | Le convoi simulé |
| `src/texts.rs` | Les textes en français et en anglais |
| `public/commands.js`, `public/vosk*` | Les commandes vocales : reconnaissance de la parole sur l'appareil (Vosk) |
| `public/map.js` | La carte : MapLibre GL JS avec le fichier de région, gardé dans le navigateur |
| `public/maplibre-gl*`, `public/pmtiles.js` | Scripts de tiers, voir [`THIRD_PARTY.md`](../../THIRD_PARTY.md) |
