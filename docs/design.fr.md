# NodusRetis Roadtrip : conception

English version: [`design.md`](design.md).

NodusRetis Roadtrip est une application pour les motards en groupe. Elle fonctionne sur
smartphone et sur tablette. Elle utilise le réseau B2 (NodusRetis). En roulage, elle
n'échange que du son, par le casque Bluetooth du motard. À l'arrêt, elle montre la carte et
les messages.

Ce document est une proposition. Les décisions déjà prises sont au § 11.

## 1. Fonctions

1. L'application utilise le cœur B2 de l'appareil. Si un cœur B2 est déjà installé, elle
   utilise celui-là.
2. Elle lit la position GPS de l'appareil, seulement si l'utilisateur l'accepte.
3. Elle utilise le casque et le micro du motard en Bluetooth (ou un autre appareil
   audio).
4. Au-dessus de 10 km/h, elle n'échange que du son avec un ou plusieurs groupes de
   motards.
5. Le motard choisit un groupe à la voix. Il passe à un échange privé avec une personne,
   puis revient au groupe. Un son confirme chaque commande.
6. D'autres appareils B2 peuvent participer : rejoindre un groupe, appeler un motard en
   privé, transcrire la voix en texte et lire un texte à voix haute, à la demande.
7. Une fonction de guidage aide à « retrouver les autres ».
8. Sous 10 km/h, elle affiche la carte.

## 2. Principes

| N° | Principe |
| --- | --- |
| P1 | **Le cœur B2 reste aussi petit que possible.** Roadtrip est une application au-dessus de B2. Tout ce qui est propre à Roadtrip est dans l'application et dans son dépôt. Le cœur B2 n'est pas la somme des applications. |
| P2 | **Un seul cœur B2 par appareil.** Une identité, des contacts et des groupes communs à toutes les applications B2 de l'appareil. |
| P3 | **Rien ne quitte l'appareil sans chiffrement de bout en bout.** Position et voix sont lisibles par les membres du groupe seulement. Tor est activé par défaut. |
| P4 | **En roulage, le son seulement.** Pas de texte ni d'image à l'écran au-dessus du seuil de vitesse, sauf en mode passager. |
| P5 | **Mêmes fonctions sur toutes les plateformes** de l'application (iOS, Android ; ordinateur et page web pour les participants qui ne roulent pas). |
| P6 | **Aucune valeur en dur.** Seuils et fréquences sont des réglages, avec une valeur par défaut. |

## 3. Ce que B2 fournit déjà

| Besoin | Fonction de B2 |
| --- | --- |
| Groupe de motards | Serveur permanent : groupe chiffré de bout en bout, invitation par lien, historique gardé pour les membres absents |
| Liens entre motos | Mesh Bluetooth quand les motos sont proches ; Internet (4G/5G) à travers Tor sinon |
| Voix du groupe | Voix en direct dans un groupe chiffré (AAC-LC 16 kHz, 16 kbit/s) |
| Échange privé | Appel privé entre deux contacts, chiffré de bout en bout |
| Images et fichiers | Fichiers chiffrés, gardés jusqu'à leur lecture |
| Énergie | Modes Plein, Éco et Auto, réglables par l'application |
| Accès au cœur | Interface de contrôle locale du nœud B2, déjà utilisée par les applications NodusRetis |

## 4. Ce que B2 ajoute : une seule fonction générique

B2 ajoute les **données d'application dans un groupe**. Une application envoie un contenu
opaque dans un groupe, avec l'identifiant de l'application. B2 le chiffre comme les autres
contenus du groupe, le transporte et le remet aux applications qui portent le même
identifiant. B2 n'interprète pas ce contenu.

Roadtrip s'en sert pour la position, le point de ralliement et l'état « en roulage » d'un
membre. D'autres applications peuvent s'en servir pour leurs propres données. Les
applications bitchat ignorent ce contenu.

Pour Roadtrip, B2 n'ajoute rien d'autre.

Les **boîtiers ESP32** étendent le réseau Bluetooth : ils servent de passerelles Wi-Fi ad hoc
ou LoRa entre les motos. C'est une extension générique du réseau B2, utile à toutes les
applications. Elle se fait dans B2, à part de Roadtrip.

## 5. Ce que contient l'application

| Partie | Rôle |
| --- | --- |
| Règles de Roadtrip (bibliothèque Rust, sans matériel ni interface) | État roulage/arrêt ; analyse des commandes vocales ; distance et direction vers un membre ; format de la position et du point de ralliement. Testée sans appareil. |
| Services de l'appareil | GPS ; route audio Bluetooth ; boutons du casque ; reconnaissance vocale et synthèse vocale de l'appareil. Une partie pour iOS, une pour Android. |
| Interface (Rust, Dioxus) | Écran de conduite ; file « à voir à l'arrêt » ; carte. Même interface sur toutes les plateformes. |
| Cartes hors ligne | Une carte OpenStreetMap par région, téléchargée avant le départ. |
| Liaison au cœur B2 | Utilise le cœur B2 de l'appareil (§ 7), ou un cœur dans l'application s'il n'y en a pas. |

L'application dépend des bibliothèques de B2 à une version fixée. Elle n'en copie pas le
code.

## 6. Fonctionnement

### 6.1 Position et vitesse

1. L'application demande l'accès à la position « pendant l'utilisation ».
2. Sans cet accès, tout fonctionne sauf la position, la carte et le guidage. Le passage
   roulage/arrêt se fait alors à la main.
3. La position est envoyée au groupe seulement, chiffrée. Elle n'est jamais envoyée dans
   un canal public.
4. La fréquence d'envoi est un réglage. Elle est plus basse à l'arrêt.
5. Un geste ou la commande « cache ma position » arrête l'envoi. L'envoi s'arrête aussi à la
   fin du roadtrip. La commande panic efface les positions gardées.

### 6.2 Roulage et arrêt

1. La vitesse vient du GPS, lissée.
2. Le seuil est un réglage. Valeur par défaut : 10 km/h.
3. L'application passe en roulage après quelques secondes au-dessus du seuil. Elle passe à
   l'arrêt après un temps plus long en dessous. Ainsi, un feu rouge ne change pas le mode.
4. Un bouton force le roulage ou l'arrêt.
5. **Mode passager** : un passager peut lever la limite « son seulement ». Il voit alors
   l'écran complet en roulage.

### 6.3 Casque Bluetooth

1. L'utilisateur associe le casque dans les réglages du système. iOS ne permet pas à une
   application de faire l'association.
2. Pendant les échanges, l'application utilise le profil « mains libres » du casque :
   micro et écouteurs.
3. Le son fonctionne écran éteint et application en arrière-plan.
4. Le son d'une application de navigation est atténué pendant qu'une personne parle.

### 6.4 Voix du groupe en roulage

1. Deux modes, au choix de chaque motard :
    - **alternat** : le motard appuie sur le bouton du casque ou du guidon pour parler ;
    - **interphone ouvert** : le micro émet seulement quand le motard parle.
2. La voix est chiffrée avec la clé du groupe.
3. Elle passe par le mesh Bluetooth quand les motos sont proches, et par Internet à
   travers Tor sinon.
4. Chaque motard envoie un seul flux. La consommation de données mobiles reste faible.

### 6.5 Rien à lire en roulage

1. L'écran montre seulement le groupe actif, l'état du casque et un grand bouton « Parler ».
2. Un texte reçu est signalé par un son, ou lu à voix haute. C'est un réglage.
3. Les images et les fichiers reçus attendent l'arrêt dans une file « à voir à l'arrêt ».

### 6.6 Commandes vocales

1. Un appui long sur le bouton du casque ouvre l'écoute d'une commande. Il n'y a pas de mot
   de réveil : le micro n'écoute pas en permanence.
2. La reconnaissance vocale se fait sur l'appareil. Rien ne part vers un service extérieur.
3. Les commandes forment une liste fermée, en français et en anglais :

    | Commande | Effet |
    | --- | --- |
    | « groupe *nom* » | Passer à ce groupe |
    | « privé *pseudo* » | Appeler cette personne en privé |
    | « retour groupe » | Finir l'échange privé et revenir au groupe |
    | « où sont les autres » | Guidage vocal vers les membres |
    | « lis les messages » | Lire à voix haute les textes reçus |
    | « silence » | Couper la voix du groupe |
    | « cache ma position » | Arrêter l'envoi de la position |

4. Chaque commande a son propre son de confirmation, puis une phrase courte, par exemple
   « Groupe Alpes ».
5. Si deux noms se ressemblent, l'application demande : « Paul ou Paula ? ».
6. Chaque contact et chaque groupe peut avoir un nom à prononcer, différent de son pseudo.

### 6.7 Échange privé et retour au groupe

1. « Privé Paul » lance un appel privé, chiffré de bout en bout.
2. Un appel reçu est annoncé : « Paul appelle ». Le bouton du casque ou « réponds » le prend.
3. Pendant l'échange privé, la voix du groupe est atténuée. Le micro sert seulement à
   l'échange privé.
4. « Retour groupe », ou la fin de l'appel, ramène au groupe. Un son distinct le confirme.

### 6.8 Autres appareils B2

1. Un ordinateur, une page web ou une tablette rejoint un groupe roadtrip. La personne
   entend la voix du groupe, parle, et appelle un motard en privé.
2. La transcription de la voix en texte et la lecture d'un texte à voix haute se font à la
   demande, sur l'appareil qui les demande.

### 6.9 Retrouver les autres

1. En roulage, le guidage est vocal : « Paul, 2,3 km, devant à droite ». La direction est
   donnée par rapport à la direction du motard.
2. Le guidage est donné à la demande, ou à un intervalle réglable.
3. Un membre peut poser un point de ralliement pour tout le groupe.
4. Pour un itinéraire routier, Roadtrip passe la position du membre à l'application de
   navigation de l'appareil.

### 6.10 Carte à l'arrêt

1. Sous le seuil, la carte montre les membres, le point de ralliement et la trace récente.
2. Les cartes viennent d'OpenStreetMap. Chaque région est un fichier, téléchargé avant le
   départ.
3. Ainsi, aucun serveur de cartes ne voit la position, et la carte fonctionne sans réseau.
4. Sur iOS, la carte est celle d'Apple, en ligne, par choix du propriétaire : pas de
   téléchargement, et Apple voit les zones affichées ([`ios.fr.md`](ios.fr.md), I16).

### 6.11 Énergie

1. En roulage, l'application met le cœur B2 en mode Plein.
2. À l'arrêt, le GPS est lu moins souvent et le cœur revient en mode Auto.

### 6.12 Métrologie

1. Le mode métrologie enregistre un journal des événements, pour analyser le roadtrip
   après coup : passages roulage/arrêt, liens (Bluetooth, Internet), latence de la voix,
   pertes, batterie, commandes vocales reconnues ou non.
2. Il est activé par défaut dans les premières versions. C'est un réglage.
3. Le journal reste sur l'appareil, chiffré. Il part seulement si l'utilisateur l'exporte.
   La commande panic l'efface.

## 7. Cœur B2 sur chaque appareil

| Appareil | Fonctionnement |
| --- | --- |
| Ordinateur | Le service B2 de l'ordinateur, comme pour les applications NodusRetis. |
| Android et iOS | Roadtrip a son propre cœur, à part de l'application NodusRetis si elle est installée. Chaque application a sa propre identité. Une synchronisation entre les deux cœurs, au seul bénéfice de l'utilisateur, pourra être étudiée plus tard. |

## 8. Dépôt et publication

1. Roadtrip a son propre dépôt, `nodus-roadtrip`, sous licence GPL-3.0-or-later.
2. Le dépôt contient l'application, sa documentation et ses versions publiées.
3. Il dépend des bibliothèques de B2 à une version fixée.

## 9. Étapes

Chaque étape finit par un essai sur le réseau simulé, puis sur des appareils Android
simulés qui rejouent une trace GPS.

1. **Fonction générique de B2** : données d'application dans un groupe.
2. **Règles et simulation** : bibliothèque des règles de Roadtrip ; scénario « convoi »
   (liens Bluetooth qui apparaissent et disparaissent selon la distance).
3. **Position** : GPS avec accord, roulage/arrêt, position partagée, carte, guidage.
4. **Son** : casque Bluetooth, voix du groupe, sons et lecture des textes en roulage.
5. **Voix** : commandes vocales, confirmations, échange privé et retour au groupe.
6. **Téléphones** : Roadtrip avec son propre cœur, Android puis iOS.
7. **Essai en convoi** : trois motos et un participant sur ordinateur, mode métrologie
   actif. Casques : Shoei avec Sena, et oreillettes Bluetooth Apple.

## 10. Limites connues

| Limite | Conséquence | Parade |
| --- | --- | --- |
| Latence de la voix à travers Tor (hypothèse : 0,5 à 1 s, à mesurer) | Gêne en interphone ouvert | Alternat par défaut ; mesh Bluetooth quand les motos sont proches |
| Portée Bluetooth entre motos en mouvement (inconnue, à mesurer) | Le mesh seul ne suffit pas | Internet mobile comme lien principal |
| Les ESP32-S3 et C6 n'ont pas de Bluetooth Classic | Pas de boîtier B2 couplé au casque avec ces puces | Le smartphone reste l'appareil audio du motard ; les boîtiers servent de passerelles (§ 4) |
| Sécurité routière | Toute interaction en roulage distrait | Son seulement, commandes courtes, bouton du casque |

## 11. Décisions

| N° | Question | Décision |
| --- | --- | --- |
| Q1 | Une application séparée dans les stores, ou un mode de l'application NodusRetis ? | Une application séparée, Roadtrip, qui partage le cœur B2 |
| Q2 | Voix du groupe : alternat, interphone ouvert, ou les deux ? | Les deux ; alternat par défaut |
| Q3 | Un passager peut-il lever la limite « son seulement » ? | Oui (mode passager) |
| Q4 | Cartes : régions téléchargées avant le départ, ou cartes en ligne à travers Tor ? | Régions téléchargées |
| Q5 | Fréquence d'envoi de la position en roulage, par défaut ? | 30 s |
| Q6 | Commandes vocales : bouton du casque, ou mot de réveil ? | Bouton du casque |
| Q7 | Pendant un échange privé, la voix du groupe est-elle coupée ou atténuée ? | Atténuée ; le micro sert seulement à l'échange privé |
| Q8 | La latence de la voix à travers Tor est-elle acceptable ? | Oui ; mesurée à l'étape 4 |
| Q9 | Quels casques pour les essais ? | Shoei avec Sena ; oreillettes Bluetooth Apple |
