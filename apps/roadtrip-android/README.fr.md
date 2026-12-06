<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# roadtrip-android (l'application Android)

Roadtrip sur téléphones et tablettes Android. L'application a son propre nœud B2, à part
de l'application NodusRetis si elle est installée : chaque application a sa propre
identité.

## Fonctionnement

1. Au démarrage, l'application démarre son nœud ([`node`](node), une bibliothèque Rust
   faite des bibliothèques B2) dans son stockage privé. Le nœud rejoint Internet (relais
   Nostr, par Tor), comme les applications B2.
2. Le nœud sert la page de Roadtrip (le dossier `b2-page` des ressources de l'application)
   et l'API de `b2 web`, sur la boucle locale du téléphone, à un port choisi par le
   système, avec un code d'accès tiré au hasard.
3. L'application montre la page dans une vue web, avec le code dans l'adresse : aucun code
   à taper. La page est celle du web ([`apps/roadtrip`](../roadtrip)).

Ce qu'une vue web ne fait pas seule, l'application le fait :

- **Lecture à voix haute** : le `speechSynthesis` de la page parle avec la voix du
  téléphone (TextToSpeech).
- **Boutons du casque** : une session média donne à la page lecture/pause (parler,
  répondre) et piste suivante ou précédente (une commande vocale).
- **Autorisations** : la position et le micro sont demandés quand la page en a besoin.
- **Écran verrouillé** : un service de premier plan de type « location » garde le trajet
  actif.

## Le nœud

[`node`](node) donne deux sorties : `libroadtrip_node.so` pour l'application, et le
programme `roadtrip-node`, le même nœud sur un ordinateur, que l'essai entre deux nœuds
utilise comme téléphone (`tests/two-nodes`, `ROADTRIP_NODE`). Il prend les bibliothèques
B2 de nodus-retis à un commit, écrit dans `node/Cargo.toml` ; `tools/node-cargo.sh` lance
cargo dessus (voir `B2_SRC`).

## Construction

```sh
tools/android-build.sh <dossier de sortie>     # depuis la racine du dépôt
```

Il faut le SDK Android avec un NDK (`ANDROID_HOME`), un JDK 17, dioxus-cli, rustup et une
clé de signature (`ROADTRIP_KEYSTORE`, `ROADTRIP_KEYSTORE_PASS`, `ROADTRIP_KEY_ALIAS`).
L'APK contient le nœud pour les téléphones (arm64-v8a) et les émulateurs (x86_64). Avec
`ROADTRIP_WEB_DEBUG=1`, la page se pilote par adb (construction d'essai).

## Essais

- `tests/two-nodes` avec `ROADTRIP_NODE` : le nœud de l'application, sur un ordinateur,
  avec la page de Roadtrip, face à un nœud `b2`.
- `tests/android/run.sh` : deux téléphones Android, une position inventée chacun.

Le workflow `Android` construit l'APK (gardé comme artefact du run) et, si des téléphones
sont donnés, lance l'essai dessus.
