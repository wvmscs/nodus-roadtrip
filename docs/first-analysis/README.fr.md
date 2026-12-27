<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Démo « roadtrip moto » : première spécification et analyse

La première spécification de la démo roadtrip par le propriétaire (novembre 2026) et son
analyse face à B2 tel qu'il était alors. Elles ont mené à NodusRetis Roadtrip ; la
conception actuelle est [`docs/design.fr.md`](../design.fr.md). Ces textes sont gardés tels
qu'ils ont été écrits, comme historique.

| Fichier | Contenu |
| --- | --- |
| `README.fr.md` | La spécification du propriétaire (ci-dessous), original en français |
| [`README.md`](README.md), [`ANALYSIS.md`](ANALYSIS.md) | Traductions anglaises (UK), versions de référence du dépôt |
| [`ANALYSIS.fr.md`](ANALYSIS.fr.md) | Analyse du 1er novembre 2026 : besoins confrontés à l'état de B2, études d'impact, risques, découpage v0, décisions D1 à D8 |

Chaque évolution tirée de cette démo commence par une étude d'impact, et le propriétaire décide au
cas par cas de l'implémenter tout de suite ou de la reporter avec une simulation.

---

# Spécification d'une application de démonstration utilisant B2

## But

Cet exemple d'application a pour but de valider les différents concepts de B2 en les
mettant en œuvre sur un cas pratique.

- On ne tentera pas de couvrir tous les manques de fonctionnalités en une seule fois.
- Nous déciderons au cas par cas de l'ajout de la fonctionnalité de suite ou de son
  report et de la mise en œuvre d'une simulation en attendant.
- Des études d'impacts seront systématiquement réalisées avant implémentation.

## Objet de l'application

- Un groupe de motards se réunit pour réaliser un roadtrip.
- Ils ont besoin de rester en contact afin d'échanger des observations pendant leur
  voyage ou pour se porter assistance.
- Des amis et parents, qui ne sont pas avec eux, souhaitent pouvoir prendre de leurs
  nouvelles et dialoguer avec eux à l'occasion. Voire pour se retrouver en cas de perte.
- Pour les motards, en route, seules les communications vocales sont tolérées (en
  Bluetooth et via les micros et écouteurs du casque). À l'arrêt, textes et images
  peuvent être échangés.

## Principe de fonctionnement

- Le roadtrip sera représenté par un groupe de réunion B2, créé ad hoc.
- Les motards et amis auront accès aux échanges dans le groupe et pourront y envoyer des
  messages texte, du vocal ou des images.
- En v0, il suffira de connaître la clé publique du groupe pour participer. Ultérieurement,
  un moyen plus adéquat d'invitation et d'authentification devra être mis en œuvre. Pour
  les motards réunis, cela pourra être un échange radio B2 entre eux.
- Les images reçues par les motards en route seront stockées localement pour être
  délivrées une fois à l'arrêt.
- Les textes reçus par les motards en route seront signalés aux motards (bip bip) ou lus
  si l'équipement de réception dispose d'un convertisseur TTS.

## Dispositions techniques

- Les smartphones seront le principal outil.
- Mais certains ESP32, dotés de la pile B2 et de l'application, alimentés par la batterie
  de la moto et invités dans le groupe par Bluetooth, pourraient être une solution
  alternative pour le vocal seulement (couplage BT avec le casque).

## Analyse

Voir [`ANALYSIS.fr.md`](ANALYSIS.fr.md).
