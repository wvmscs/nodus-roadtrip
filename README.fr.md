# NodusRetis Roadtrip

Une application pour les motards en groupe, sur le réseau B2 (NodusRetis) : le son seulement
en roulage, par le casque Bluetooth du motard ; « retrouver les autres » ; carte à l'arrêt.

English version: [`README.md`](README.md).

## État

- `crates/roadtrip-core` : les règles de l'application, testées sur un convoi simulé.
- `apps/roadtrip` : l'application, dans un navigateur web pour l'instant : l'écran de
  conduite (son seulement), l'écran à l'arrêt (carte hors ligne, groupe, point de
  rendez-vous), le GPS avec l'accord de l'utilisateur, et une démo avec un convoi simulé.
  La page servie par `b2 web` d'un nœud B2 partage la position avec un groupe du nœud,
  donne la voix de groupe (alternat ou interphone ouvert, bouton du casque) et signale ou
  lit les textes qui arrivent en route.

Essai entre deux nœuds B2 : [`tests/two-nodes`](tests/two-nodes).

Conception : [`docs/design.fr.md`](docs/design.fr.md)
([`docs/design.md`](docs/design.md)). Première spécification et analyse de la démo, gardées
comme historique : [`docs/first-analysis/`](docs/first-analysis/README.fr.md).

## Place à côté de B2

Roadtrip est une application au-dessus de B2. Tout ce qui est propre à Roadtrip reste dans ce
dépôt. Il dépend des bibliothèques de B2 de [wvmscs/nodus-retis](https://github.com/wvmscs/nodus-retis)
à une version fixée, et n'en copie pas le code.

## Licence

GPL-3.0-or-later. Voir [`LICENSE`](LICENSE).
