Un voisin est un autre nœud avec lequel PaxNet maintient une connexion permanente et échange des destinations. Les deux exploitants
inscrivent la liaison.

![Quatre nœuds avec FlexNet et NET/ROM, et ce que DB0XYZ en connaît](drawing:paxnet-net)

## Inscrire des voisins {#add}

1. Configurez la liaison comme périphérique, par exemple [AXUDP](page:axudp).
2. Relevez le numéro de port du canal sous **Outils › PaxNet**, page **Canaux**.
3. Sur la page **Voisins**, inscrivez une ligne par voisin.
4. Sur les canaux réservés aux liaisons, décochez **Ouvert aux utilisateurs**. Le voisin et tout ce qui arrive par lui restent admis.

![Trois voisins : FlexNet, NET/ROM et une BBS](scene:paxnet-neighbours)

Structure d’une ligne : `port callsign [digipeaters] [kind] [number] [character]`

| Ligne | Voisin |
|---|---|
| `2 DB0ABC` | FlexNet sur le port 2 |
| `1 DB0ABC DB0DIG` | FlexNet sur le port 1 via le digipeater DB0DIG |
| `3 DB0NET NETROM 192` | NET/ROM avec la qualité 192 |
| `3 DB0NET INP3` | NET/ROM avec INP3 |
| `1 DB0MBX-8 LOCAL` | station sans protocole de réseau, voir [BBS rattachée au nœud](page:paxnet-local) |

## FlexNet {#flexnet}

Les coûts sont des temps de parcours en 1/10 s. PaxNet mesure chaque liaison en continu et choisit le chemin dont la somme est la plus
petite. Un caractère à la fin de la ligne restreint ce qui est annoncé :

| Caractère | Effet |
|---|---|
| `-` | le voisin lui-même n’est pas annoncé aux autres |
| `!` | les destinations du voisin ne sont pas annoncées aux autres |
| `>` | les deux |
| `)` | les deux, et les utilisateurs ne voient pas le voisin |
| `+` | coût augmenté de 2000, seulement chemin de secours |
| `=` | les destinations du voisin ne sont pas annoncées aux autres, et lui-même n’en reçoit aucune |
| `<` | le voisin ne reçoit aucune destination |

::: since 4.0.4070
Si un chemin tombe en panne ou se dégrade, PaxNet en prend aussitôt un autre lorsque le coût de celui-ci montre qu’il ne revient pas par
PaxNet lui-même. Sinon, il retire la destination et attend que les voisins le sachent : 30 s et deux temps de parcours de la liaison la plus
lente, au plus 5 minutes tant que les coûts annoncés augmentent encore. Pendant ce temps, la destination manque dans la liste.

Une liaison qui tombe en panne plus de trois fois en une heure coûte 20 de plus pour chaque panne supplémentaire, jusqu’à ce que celle-ci
remonte à une heure. Si PaxNet doit répéter des trames, le coût augmente avec leur proportion : si une trame sur deux part deux fois, le
temps de parcours de la liaison compte une fois et demie, au plus quatre fois. Si une liaison devient soudain plus lente, son coût augmente
après trois mesures.

Si une demande de connexion revient à PaxNet par d’autres nœuds ou si la liaison tombe en panne pendant l’établissement, PaxNet essaie une
fois par un autre chemin. S’il n’y en a pas, l’appelant reçoit aussitôt un refus. Si la station appelée ne répond pas ou refuse, il n’y a
pas d’autre tentative.
:::

Avec **Trouver lui-même les voisins FlexNet** sur la page **Canaux**, les nœuds d’un canal commun s’appellent par des trames UI à `FLXNET`
et établissent la liaison sans inscription. Cela convient aux canaux où ne travaillent que des nœuds connus.

::: since 4.0.4071
Une station trouvée ainsi ne compte comme nœud qu’après avoir envoyé l’init FlexNet sur la liaison. Jusque-là, elle n’a que les droits d’un
utilisateur : si elle se connecte à PaxNet et envoie du texte, ou rien pendant 30 secondes, elle reçoit l’invite.
:::

## NET/ROM {#netrom}

1. Sur la page **Réseau**, donnez un **Alias** de six caractères au plus. Sans alias, NET/ROM est désactivé.
2. Inscrivez le voisin avec `NETROM` et la qualité, ou avec `INP3`.
3. Cochez pour le canal **NET/ROM : émettre et accepter NODES** si des broadcasts doivent y passer. Avec INP3, les voisins échangent leurs
   destinations par la liaison.

PaxNet atteint les voisins NET/ROM et les nœuds situés derrière eux par des circuits, les destinations FlexNet par la couche 2.

## L’autre côté {#other-side}

Dans les exemples, PaxNet est DB0XYZ à l’adresse `paxnet.example.org` ; les deux côtés utilisent le port UDP 10093.

### (X)NET {#xnet}

Dans `AUTOEXEC.NET`, port 1 :

```
att ip0 axudp 1 1 l10093 d10093 <IP of DB0XYZ>
router flexnet add 1 DB0XYZ
```

Pour NET/ROM et INP3, au lieu de la deuxième ligne :

```
po 1 acon 1
po 1 quality 200
router bc add 1 DB0XYZ
```

(X)NET répond toujours à l’adresse et au port inscrits. Derrière un NAT, une redirection de port est donc nécessaire du côté de PaxNet.

### LinBPQ {#linbpq}

Dans `bpq32.cfg` pour NET/ROM :

```
PORT
 PORTNUM=2
 ID=AXUDP
 DRIVER=BPQAXIP
 QUALITY=200
 CONFIG
 UDP 10093
 BROADCAST NODES
 MAP DB0XYZ paxnet.example.org UDP 10093 B
ENDPORT

ROUTES:
DB0XYZ,200,2
***
```

INP3 a besoin de `ENABLEINP3=1` dans le port, de la route `DB0XYZ,200,2,0,0,0,1` et, au niveau global, de `PREFERINP3ROUTES=1`. LinBPQ
rejette les trames des stations sans entrée `MAP` ; les connexions par NET/ROM ne sont pas concernées.

### FlexNet32 {#flexnet32}

1. Dans FlexNet, ajoutez un canal avec le pilote AXIP. Indiquez l’adresse IPv4 et le port UDP de PaxNet ainsi que votre propre port ; la
   valeur par défaut est 93.
2. Sur ce canal, inscrivez DB0XYZ comme liaison.

FlexNet32 vérifie l’adresse et le port de l’expéditeur. Derrière un NAT, le routeur doit laisser le port inchangé.

### PaxNet {#paxnet}

Les deux côtés inscrivent le périphérique et la ligne du voisin. Si la ligne manque d’un côté, le nœud y apparaît comme un utilisateur
ordinaire à l’invite.

## Chemins de recherche pour FIND {#find}

`FIND` appelle sur tous les canaux ouverts aux utilisateurs. Des entrées sous **Chemins de recherche pour FIND** remplacent ce réglage par
défaut, par exemple `1` pour le port 1 en direct et `1 DB0DIG` via un digipeater.

Le chemin de recherche `14 DB0ABC` passe par un nœud voisin : il transmet l’appel et trouve ainsi des stations à son accès utilisateur.
Avec FlexNet, il faut y ajouter le SSID du port des utilisateurs, par exemple `14 DB0ABC-3`. Chaque accès est un chemin de recherche
à part ; la réponse indique celui où se trouve la station.

::: since 4.0.4064
Le nœud du chemin de recherche n’a pas besoin d’être un voisin : PaxNet insère lui-même les nœuds intermédiaires, comme avec `CONNECT`,
même si le chemin passe par un autre port. Le port indiqué s’applique si PaxNet y entend ce nœud en direct ou ne connaît aucun chemin
vers lui.
:::

PaxNet lui-même transmet l’appel de recherche d’un autre nœud, pour une station qu’il ne connaît pas, sur tous les ports des utilisateurs.

## Paramètres du réseau {#settings}

| Réglage | Signification |
|---|---|
| **Alias** | nom dans NET/ROM, vide : pas de NET/ROM |
| **Émettre NODES toutes les** | intervalle des broadcasts en minutes, 60 par défaut, 0 = jamais |
| **Horizon** | les destinations FlexNet qui ont ce temps de parcours ou plus sont ignorées, 16 à 5000, 3000 par défaut |
| **Chemins de recherche pour FIND** | ports et digipeaters pour `FIND` |

## Dépannage {#trouble}

`LINKS` à l’invite et **Affichage › État de PaxNet** montrent l’état, le [moniteur](page:monitor) les trames.

État **connexion**
:   Le voisin ne répond pas. Vérifiez la liaison, le numéro de port et l’indicatif avec son SSID.

État **en attente**
:   La couche 2 est établie, le protocole de réseau ne se manifeste pas : l’entrée manque de l’autre côté, ou celui-ci est configuré pour
    l’autre protocole.

État **connecté**, mais aucune destination
:   Avec FlexNet, le premier échange dure jusqu’à quelques minutes après l’établissement. Si la liste reste vide, un caractère dans la
    ligne de l’autre côté retient les destinations.

Coût 600 peu après l’établissement
:   Le temps de parcours n’est pas encore mesuré. La valeur baisse avec les mesures suivantes. Après une panne de la liaison, FlexNet
    affiche plus longtemps à ses utilisateurs des coûts élevés, car sa moyenne commence à 600 ; PaxNet corrige cela à partir de la version
    4.0.4070.

« Ligne non comprise »
:   L’ordre des indications est faux, ou le numéro de port manque.
