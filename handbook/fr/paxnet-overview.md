PaxNet est le nœud intégré à Paxon. Il relie plusieurs canaux radio et liaisons IP : les stations s’y connectent, indiquent leur
destination à l’invite et y sont acheminées. Avec les nœuds voisins, il échange des destinations par FlexNet et NET/ROM.

Pour utiliser Paxon comme terminal, PaxNet n’est pas nécessaire. Il est désactivé tant que vous ne le configurez pas.

![Utilisateurs, voisins et votre propre terminal sur PaxNet](drawing:paxnet)

## Fonctions {#functions}

| Domaine | Fonctions |
|---|---|
| Utilisateurs | invite avec les commandes de FlexNet, connexions par tous les canaux, recherche de stations, convers |
| Transit | connexions à travers le nœud, chaque tronçon ayant sa propre connexion ; les trames UI sont répétées |
| FlexNet | mesure du temps de parcours, destinations, recherche de chemin, compression des en-têtes, voisins qui se trouvent d’eux-mêmes |
| NET/ROM | `NODES`, circuits, INP3 |
| Canal radio | maître DAMA, plusieurs canaux sur un émetteur |
| Exploitation | balises, liste de blocage, maintenance par le sysop par radio, redémarrage bref sans perte des connexions |

Un routeur IP n’en fait pas partie. Une BBS existante peut être [rattachée](page:paxnet-local).

::: since 4.0.4069
PaxNet a aussi sa [propre BBS](page:paxnet-mailbox) pour les messages au nœud, sans store and forward.
:::

## Canaux {#channels}

PaxNet travaille sur tous les périphériques pour lesquels Paxon gère lui-même la couche 2 : AXUDP, AXIP, IPKISS, 6PACK, KISS série et sur
TCP, SRP, modems AATiS, TNC7multi, PR430, AGWPE et soundmodem. Les TNC en mode hôte et `PC/FlexNet` gèrent la couche 2 dans le périphérique
et ne conviennent pas aux liaisons avec des voisins.

::: since 4.0.4066
Comme [accès](page:paxnet-ports#access) pour les utilisateurs, PaxNet se sert aussi des TNC en mode hôte et de `PC/FlexNet`.
:::

## Correspondants éprouvés {#tested}

| Logiciel | Éprouvé |
|---|---|
| (X)NET 1.39 | FlexNet, NET/ROM, INP3, convers, comme esclave du maître DAMA |
| LinBPQ 6.0.26 | NET/ROM, INP3 ; FlexNet avec l’extension FlexNet |
| FlexNet32 3.3g | FlexNet par AXUDP |
| conversd-saupp 1.70a | convers par TCP |

## Mode de fonctionnement {#mode}

Le nœud fonctionne dans le core, un par core. Quand PaxNet est activé, celui-ci continue après la dernière fenêtre, jusqu’à la fermeture
de la session sur l’ordinateur. Pour une exploitation permanente, le [service](page:without-window#system-service) convient, y compris sur
un [ordinateur sans bureau](page:paxnet-headless).

## Licence {#licence}

Un nœud sur l’air est une station à fonctionnement automatique. Selon le pays, il faut pour cela un indicatif propre ou une autorisation
particulière, en Allemagne celle de la Bundesnetzagentur. Éclaircissez ce point avant que PaxNet n’émette sur un canal radio. Pour faire
connaissance, une liaison AXUDP suffit.

## Pages de cette partie {#pages}

| Tâche | Page |
|---|---|
| mettre le nœud en service | [Configurer PaxNet](page:paxnet-setup) |
| utiliser le nœud | [Commandes à l’invite](page:paxnet-visitor), [Convers](page:convers) |
| le relier à d’autres nœuds | [Voisins](page:paxnet-neighbours), [Partenaires du convers](page:convers-partners) |
| adapter les canaux radio | [Canaux et numéros de port](page:paxnet-ports) |
| exploiter une BBS | [BBS intégrée](page:paxnet-mailbox) |
| rattacher une BBS | [BBS rattachée au nœud](page:paxnet-local) |
| assurer la maintenance par radio | [Sysop](page:paxnet-sysop) |
| surveiller, bloquer, émettre des balises | [Exploitation](page:paxnet-operation) |
