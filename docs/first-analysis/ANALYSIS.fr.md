<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Démo roadtrip moto : analyse

1er novembre 2026, sur B2 tel qu'il était ce jour-là. Spécification : [`README.fr.md`](README.fr.md). English version: [`ANALYSIS.md`](ANALYSIS.md).

La démo est faisable en v0 avec les smartphones, sans le boîtier ESP32 : environ la moitié
des briques existe déjà (groupe chiffré, mesh BLE, Internet par Nostr, passerelles), il
manque surtout les médias, l'historique pour les absents et l'application mobile elle-même.

Analyse faite par lecture de code, sans essai sur matériel. Rien n'est codé : chaque manque
porte une proposition « maintenant » ou « reporter + simulation », à trancher au cas par cas.

Trois constats changent la lecture de la spec :

- **La « clé publique du groupe » ne peut pas suffire à lire le groupe.** Une clé qui donne
  accès aux échanges est un secret partagé. En v0, le groupe se représente par un ticket
  (identifiant public + secret du groupe), et B2 sait déjà presque le faire avec un canal
  protégé dont le mot de passe est tiré au hasard.
- **Entre motos, l'Internet mobile (4G/5G) sera le lien principal, le BLE le lien de
  secours.** La portée BLE 4.x entre motos espacées de 50 à 200 m est incertaine
  (hypothèse à mesurer) ; le mesh BLE sert à l'arrêt et en zone blanche.
- **Les cartes ESP32-S3 et C6 ne peuvent pas se coupler à un casque** : ils n'ont pas de
  Bluetooth Classic (profils HFP/A2DP des casques). Le boîtier vocal se reporte, simulé par
  un Raspberry Pi qui, lui, a le Bluetooth Classic.

À décider par le propriétaire : les huit décisions D1 à D8 de la dernière section.

## Ce que B2 sait faire aujourd'hui

Le cœur couvre le transport et la sécurité d'un groupe de texte ; il ne transporte ni image
ni son, et ne garde pas l'historique d'un canal.

| Brique | État sur `main` | Utile à la démo pour |
| --- | --- | --- |
| Canaux (`b2-node`) | Publics, ou protégés par mot de passe (clé Argon2id, ChaCha20-Poly1305). Propriété du canal au premier arrivé (TOFU). | Le groupe du roadtrip |
| Charge d'un message de canal (`b2-proto`) | `ChannelBody::Plain(String)` ou `Encrypted(Vec<u8>)` : texte seulement. Paquet jusqu'à 64 Kio, fragmenté par lien. | Texte ; base pour les médias |
| Mesh (`b2-mesh`) | Inondation TTL 7, dédup, 20 paquets/s par émetteur (rafale 60). Store-and-forward des seuls paquets **adressés** (512, 12 h) : un message de canal n'est pas gardé. | Relais entre motos |
| BLE (`b2-transport-ble`, POC mobiles) | Code fait, jamais essayé sur matériel ; défauts connus du transport BLE. | Lien local entre motards |
| Nostr (`b2-transport-nostr`) | Événements **éphémères** (le relais ne stocke rien), trame max 16 Kio, Tor possible. | Amis distants, motards en 4G |
| Passerelles Matrix / Discord (`b2-bridge`) | Relaient un canal, protégé compris s'il est listé ; texte tronqué à 2000 caractères. Discord essayé en réel. | Amis sans l'app B2 |
| Stockage (`b2-store`) | SQLCipher, messages, contacts, canaux ; panic. Pas de pièces jointes. | Messages reçus en route |
| Interfaces | CLI `b2` complète ; `b2-ffi` (Swift/Kotlin) : rejoindre, envoyer, lire un canal, événements JSON. POC iOS jamais compilé dans Xcode, POC Android non essayé. | L'app des motards |
| ESP32 (`firmware/b2-esp32`) | Relais mesh sans identité ni clé, ou radio USB ; périphérique BLE seulement ; jamais flashé. | Relais seulement, pas le vocal |

Sources (dans le dépôt de B2, nodus-retis) : `docs/ARCHITECTURE.fr.md`, README des crates,
`crates/b2-proto/src/payload.rs`, `crates/b2-mesh/src/router.rs`, document d'architecture
v2 (`docs/architecture-phase1-v2.fr.md`) et une étude BLE faite sur un banc d'essai.

## Besoin par besoin

Sur 14 besoins, un seul est déjà couvert (B9), 10 sont proposés pour la v0 et 3 sont à
reporter avec une simulation. « Maintenant » et « reporter » sont des propositions.

| # | Besoin (spec) | Ce qui existe | Ce qui manque | Proposition |
| --- | --- | --- | --- | --- |
| B1 | Groupe ad hoc, accessible par sa clé | Canal protégé par mot de passe, chiffré | Un « ticket » de groupe (id public + secret aléatoire de 32 o) en texte ou QR ; nom de canal dérivé de l'id ; propriété prouvée par la clé du créateur au lieu du TOFU | **Maintenant** (petit) |
| B2 | Texte à l'arrêt | Messages de canal, CLI, FFI | L'écran de l'app | **Maintenant** (avec l'app, B14) |
| B3 | Images à l'arrêt | Rien : la charge est du texte | Type de contenu « média » découpé en morceaux, haché, réassemblé et stocké ; compression côté app (environ 50 Kio par image) | **Maintenant**, Internet d'abord, taille plafonnée en BLE |
| B4 | Vocal en roulant : messages vocaux (« talkie différé ») | Rien | Enregistrement par le micro du casque, encodage Opus 8 à 12 kbit/s, envoi comme média (B3), lecture automatique en route | **Maintenant**, après B3 |
| B5 | Vocal en roulant : interphone en direct | Rien | Flux temps réel, gigue, priorité sur le mesh, duplex | **Reporter** ; simuler latence et pertes dans `b2-transport-sim` |
| B6 | Images reçues en route gardées pour l'arrêt | Stockage chiffré des messages | Pièces jointes dans `b2-store` ; file « à voir à l'arrêt » dans l'app | **Maintenant** (vient avec B3 et B8) |
| B7 | Texte reçu en route : bip ou lecture TTS | Événements du nœud vers l'app | Bip et TTS natifs (AVSpeechSynthesizer, TextToSpeech Android) sur la sortie Bluetooth du casque | **Maintenant**, côté app |
| B8 | Savoir si le motard roule | Rien | Interrupteur « en route / à l'arrêt » manuel ; plus tard détection par vitesse GPS ou activité | **Maintenant** en manuel, auto **reporté** |
| B9 | Amis distants en direct | Nostr (un relais privé), passerelle Discord | Rien d'obligatoire : un ami avec l'app ou la CLI rejoint par Nostr | **Existe** ; à essayer en réel |
| B10 | Amis absents : rattraper ce qui s'est dit | Rien : Nostr éphémère, canaux non gardés par le mesh | Historique du groupe : événements Nostr conservés par le relais privé et relus à la connexion | **Maintenant** (ou passerelle Discord sans code, voir D2) |
| B11 | Se retrouver en cas de perte | Rien | Partage de position (lien géo en v0, charge « position » plus tard) | **v0 : lien texte** ; charge dédiée **reportée** |
| B12 | Invitation par échange radio entre motards | Messages privés Noise XX sur BLE | Envoyer le ticket B1 dans un message privé, accepté par le destinataire | **Reporter** juste après v0 (petit une fois B1 fait) |
| B13 | ESP32 sur batterie moto, couplé au casque | Relais ESP32 sans identité | Bluetooth Classic, identité et clé de groupe, codec audio : voir Risques | **Reporter** ; simuler avec un Raspberry Pi |
| B14 | Smartphones, outil principal | `b2-ffi`, POC iOS/Android radio seulement | Une vraie app (groupe, fil, médias, mode route) ; les POC n'ont jamais tourné | **Maintenant**, une seule plateforme d'abord (D8) |

## Études d'impact sommaires

Le gros morceau est le contenu « média » (B3, B4, B6) : il touche le protocole, le stockage
et le mesh. Le reste est local à l'app ou petit. Tailles : S = quelques jours, M = une à
deux semaines, L = plus (estimations, sans essai).

| Lot | Crates touchés | Protocole | Taille | Points d'attention |
| --- | --- | --- | --- | --- |
| Ticket de groupe (B1) | `b2-crypto`, `b2-node`, `b2-cli`, `b2-ffi` | Nouveau sens du nom de canal ; `ModAction` prouvé par la clé du groupe | S | Le ticket est un secret : qui l'a lit tout. Pas de révocation en v0 : changer de groupe. Argon2id devient inutile si le secret est aléatoire. |
| Médias (B3, B6) | `b2-proto`, `b2-node`, `b2-store`, `b2-ffi`, passerelles | Nouvelle variante de charge (manifeste + morceaux de 8 à 12 Kio) ; version du protocole à monter | M | Une image de 50 Kio fait environ 5 morceaux sous la trame Nostr de 16 Kio. En BLE, chaque morceau est inondé sur tout le mesh : plafonner, ou ne passer qu'en Internet. Les passerelles n'envoient que du texte : lien ou mention « [image] ». |
| Messages vocaux (B4) | `b2-ffi` + apps ; codec dans l'app ou en Rust | Réutilise les médias | M | 10 s d'Opus à 10 kbit/s font environ 12 Kio, soit un morceau. Session audio du casque (HFP) en arrière-plan : mode « audio » sur iOS, service au premier plan sur Android. |
| Bip, TTS, mode route (B7, B8) | Apps seulement | Aucun | S | Tout passe par la sortie audio du casque déjà couplé au téléphone. L'app ne doit rien afficher en route. |
| Historique du groupe (B10) | `b2-transport-nostr`, `b2-node` | Un second type d'événement Nostr, conservé ; relecture « depuis » à la connexion | S à M | Le relais garde le trafic chiffré du groupe : il voit qui poste quand. Durée de rétention à fixer. Les absents rattrapent ; le mesh BLE, non. |
| App mobile (B14) | `platforms/ios` ou `android`, `b2-ffi` | Aucun | L | Préalables : corriger les défauts connus du transport BLE et faire tourner le POC sur l'iPhone. C'est le chemin critique de la démo. |
| Boîtier vocal (B13) | Firmware à réécrire ou nouvelle cible Linux | Le boîtier devient un nœud complet (identité, clé de groupe) | L | Voir Risques : les cartes ESP32-S3 et C6 ne conviennent pas. |

Simulations proposées pour ce qui est reporté : un scénario « convoi » dans
`b2-transport-sim` (liens BLE qui montent et tombent selon la distance entre motos, bascule
sur Internet) ; un faux flux audio pour mesurer latence et pertes de l'interphone en direct
(B5) ; un Raspberry Pi avec casque Bluetooth comme boîtier vocal (B13).

## Risques

Le risque principal est matériel : le boîtier vocal ESP32 tel que décrit n'est pas
réalisable avec les cartes ESP32-S3 et C6. Les faits marqués « hypothèse » sont à vérifier avant
toute implémentation.

| Risque | Gravité | Ce qui le fonde | Parade proposée |
| --- | --- | --- | --- |
| ESP32-S3 et C6 sans Bluetooth Classic, donc sans HFP ni A2DP | Bloquant pour B13 | Fiches Espressif : S3 = BLE 5.0, C6 = BLE 5.3, pas de BR/EDR. Les casques moto courants (Sena, Cardo) se couplent en HFP/A2DP Classic (hypothèse pour les modèles récents). | Pi Zero 2 W ou Pi 4 (Bluetooth Classic, BlueZ + PipeWire en passerelle HFP) ; ou ESP32 d'origine (WROVER), seul de la famille à avoir le Classic. |
| BLE Audio (LE Audio, LC3) comme contournement | Majeur | Demande les canaux isochrones de BLE 5.2 : absents du S3 (5.0). Support LE Audio d'ESP-IDF sur le C6 non confirmé (hypothèse). Peu de casques moto en LE Audio (hypothèse). | Ne pas en dépendre en v0 ; veille. |
| Pas de Bluetooth Classic dans la pile Rust embarquée | Majeur | Le firmware B2 utilise esp-radio + trouble-host, qui ne font que le BLE. Le Classic de l'ESP32 d'origine passe par Bluedroid (ESP-IDF, C). | Si ESP32 d'origine : firmware ESP-IDF (esp-idf-svc), une autre chaîne que l'actuelle. Le Pi garde le Rust std et `b2-node` tel quel. |
| Le boîtier devient un nœud complet | Majeur | Le relais ESP32 n'a ni identité ni clé, par conception. Lire le groupe exige le secret du groupe. | Accepter un nœud complet sur Pi ; prévoir le panic du boîtier (vol de moto). |
| Portée BLE entre motos en mouvement | Majeur | BLE 4.x en 1M PHY, casques et carrosserie ; le Coded PHY n'existe pas chez Apple (étude BLE). Portée réelle inconnue (hypothèse). | Internet mobile en lien principal, BLE en secours ; mesurer au banc puis en roulant. |
| iOS en arrière-plan | Majeur | BLE invisible aux non-Apple en arrière-plan (étude BLE) ; audio en arrière-plan à déclarer. | Mode « audio » pendant le trajet ; Nostr en 4G pour ne pas dépendre du BLE. |
| Inondation du mesh par les médias | Majeur | Chaque morceau est relayé par tous (TTL 7), limite de 20 paquets/s par émetteur. | Plafond de taille en BLE, TTL réduit pour les médias, ou médias par Internet seulement. |
| Ticket de groupe diffusé | Mineur en démo | Qui a le ticket lit et écrit ; pas de révocation. | Groupe jetable par roadtrip ; invitation et authentification en lot suivant (B12). |
| Métadonnées sur le relais Nostr | Mineur | Le relais voit volume et horaire ; avec l'historique, il garde aussi le chiffré. | Un relais privé, rétention courte, Tor en option. |
| Sécurité routière et règles d'usage | Majeur | Toute interaction en roulant distrait. Le Code de la route encadre les dispositifs audio au guidon (texte à vérifier pour les systèmes intégrés au casque). | Aucun écran en route, lecture automatique, un seul bouton d'enregistrement (commande du casque si possible). |
| Alimentation sur la batterie moto | Mineur | 12 V bruité, coupure au contact. | Convertisseur 12 V vers 5 V sous contact, arrêt propre ; base SQLCipher tolérante aux coupures à essayer. |

## Découpage v0 et décisions

La v0 tient en six lots, dans cet ordre ; chaque lot commence par son étude d'impact
détaillée et se termine par un test sur le transport simulé.

1. **Préalable** : corriger les défauts connus du transport BLE, faire tourner le POC sur
   un iPhone et un iPad, campagne BLE au banc.
2. **Groupe** : ticket de groupe (B1) et historique sur le relais Nostr privé (B10).
   Testable en CLI seule, sans mobile.
3. **App texte** : fil du groupe, envoi de texte, interrupteur route/arrêt, bip et TTS dans
   le casque (B2, B7, B8, B14).
4. **Images** : contenu média découpé, stockage des pièces jointes, file « à voir à
   l'arrêt » (B3, B6). Dépend du lot 2 pour l'historique.
5. **Messages vocaux** : enregistrement par le casque, Opus, lecture automatique en route
   (B4). Dépend du lot 4.
6. **Essai de démo** : 3 téléphones en convoi (BLE et 4G), un ami distant en CLI ou sur
   Discord par la passerelle. Position partagée en lien texte (B11).

Hors v0, avec simulation en attendant : interphone en direct (B5), invitation par radio
(B12), boîtier vocal (B13), charge « position » dédiée.

| Décision | Options | Recommandation |
| --- | --- | --- |
| D1 Groupe par clé | Ticket id + secret ; ou canal à mot de passe aléatoire sans code | Ticket (lot 2), le mot de passe aléatoire pour essayer dès maintenant |
| D2 Historique pour les absents | Nostr conservé sur le relais privé ; ou passerelle Discord seule (zéro code, mais Discord lit le groupe en clair) | Nostr conservé ; Discord en simulation des amis |
| D3 Images en BLE | Plafonnées (par exemple 60 Kio) ; ou Internet seulement | Internet seulement en v0, BLE après mesure |
| D4 Vocal en roulant | Messages vocaux maintenant, direct reporté ; ou direct d'emblée | Messages vocaux maintenant |
| D5 Codec | Opus dans l'app (natif) ; ou Opus en Rust dans le cœur | Rust (`b2-ffi`), un seul codec pour iOS, Android et Pi |
| D6 Boîtier vocal | Reporter et simuler sur Pi ; acheter un ESP32 d'origine ; abandonner | Reporter, simuler sur un Pi (Zero 2 W si achat) |
| D7 Détection route/arrêt | Manuelle ; automatique (GPS, activité) | Manuelle en v0 |
| D8 Première plateforme | iOS (un iPhone et un iPad) ; Android | iOS, puis Android |

Questions ouvertes : quels casques ont les motards (marque, modèle, interphone déjà
utilisé) ; combien de motos et d'amis pour la démo ; durée de rétention acceptable sur le
relais.
