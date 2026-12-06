# NodusRetis Roadtrip

Une application pour les motards en groupe, sur le réseau B2 (NodusRetis) : le son seulement
en roulage, par le casque Bluetooth du motard ; « retrouver les autres » ; carte à l'arrêt.

English version: [`README.md`](README.md).

## État

Premier code : les règles de l'application (`crates/roadtrip-core`), testées sur un
convoi simulé. Pas encore d'interface. Conception : [`docs/design.fr.md`](docs/design.fr.md)
([`docs/design.md`](docs/design.md)).

## Place à côté de B2

Roadtrip est une application au-dessus de B2. Tout ce qui est propre à Roadtrip reste dans ce
dépôt. Il dépend des bibliothèques de B2 de [wvmscs/nodus-retis](https://github.com/wvmscs/nodus-retis)
à une version fixée, et n'en copie pas le code.

## Licence

GPL-3.0-or-later. Voir [`LICENSE`](LICENSE).
