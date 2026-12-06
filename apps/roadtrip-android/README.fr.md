<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# roadtrip-android (l'application Android)

Roadtrip sur téléphones et tablettes Android. L'application n'a pas de nœud B2 à elle :
elle utilise le nœud de l'application NodusRetis. Le téléphone garde un seul nœud et une
seule identité. Sans NodusRetis, elle demande de l'installer.

## Fonctionnement

1. Roadtrip se lie au service partenaire de l'application NodusRetis. Android ne le permet
   qu'à une application signée avec la même clé (voir `docs/PARTNER-APPS.md` dans
   nodus-retis).
2. NodusRetis sert la page de Roadtrip (le dossier `b2-page` des ressources de cette
   application) et l'API de `b2 web`, sur l'adresse de bouclage du téléphone, avec un code
   d'accès tiré au hasard.
3. Roadtrip affiche la page dans une vue web, avec le code dans l'adresse : aucun code à
   taper. La page est celle du web ([`apps/roadtrip`](../roadtrip)).

Ce qu'une vue web ne fait pas seule, l'application le fait :

- **Lecture à voix haute** : le `speechSynthesis` de la page parle avec la voix du
  téléphone (TextToSpeech).
- **Boutons du casque** : une session média donne à la page lecture/pause (parler,
  répondre) et piste suivante ou précédente (une commande vocale).
- **Autorisations** : la position et le micro sont demandés quand la page en a besoin.
- **Écran verrouillé** : un service de premier plan de type « position » garde le trajet.

## Construction

```sh
tools/android-build.sh <dossier de sortie>     # depuis la racine du dépôt
```

Il faut le SDK Android (`ANDROID_HOME`), un JDK 17, dioxus-cli et la clé de signature de
l'application NodusRetis (`ROADTRIP_KEYSTORE`, `ROADTRIP_KEYSTORE_PASS`,
`ROADTRIP_KEY_ALIAS`). Avec `ROADTRIP_WEB_DEBUG=1`, la page se pilote par adb (version
d'essai).

## Essai

`tests/android/run.sh` : deux téléphones (émulateurs) avec NodusRetis, une position
synthétique chacun. Le workflow `Android` construit l'APK et lance l'essai sur le runner du
projet.
