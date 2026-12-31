Le convers est une conférence en canaux. PaxNet contient son propre serveur convers selon le protocole de ppconvers, qui peut être relié à
ceux d’autres nœuds.

## Entrée {#start}

À l’invite du nœud, `CONVERS 7` passe sur le canal 7 ; sans numéro, sur le canal 0. Les numéros valables vont de 0 à 32767.

![Le canal 7 du convers avec des participants sur deux nœuds](scene:convers)

- Un texte sans `/` va à tous ceux du canal.
- `/personal Anna, Sample City` fait connaître le nom et le lieu ; le serveur retient ce texte durablement.
- `/quit` quitte le convers et ramène à l’invite.

Les commandes peuvent être abrégées. Le délai d’inactivité du nœud ne vaut pas dans le convers.

::: since 4.0.4070
Les lignes du serveur commencent par `*** `, en minuscules et sans point, comme à l’[invite](page:paxnet-visitor#prompt). À l’entrée, il
indique le nombre de participants et le canal ; à la sortie, il écrit `*** 73 de db0xyz`.

- `/help who` affiche les lignes de l’aide sur une commande ; l’aide écrit en majuscules les lettres qui suffisent.
- `/mail` mène directement à la [BBS](page:paxnet-mailbox) du nœud, s’il en a une.
- Une ligne qui ne contient que `quit`, `bye`, `exit` ou `help` ne va pas au canal : le serveur indique la commande avec `/`.
:::

::: since 4.0.4069
D’autres nœuds et serveurs déconnectent qui n’envoie rien pendant longtemps. Dans le convers, Paxon envoie donc une ligne vide 25 minutes
après votre dernière ligne ; ni les autres ni vous ne la voyez. Il ne le fait pas dans le chat de BPQ.
:::

## Canaux {#channels}

| Commande | Effet |
|---|---|
| `/channel 9` | rejoint le canal 9 ou en fait le canal actuel ; les autres sont conservés |
| `/leave 9` | quitte le canal 9 |
| `/list` | canaux avec sujet et participants |
| `/topic Antennas` | fixe le sujet, `/topic @` l’efface |
| `/invite dl2abc` | invite sur le canal actuel |

## Participants {#users}

| Commande | Sortie |
|---|---|
| `/who` | canaux et participants |
| `/who *` | participants du canal actuel, en détail |
| `/who @db0abc` | participants sur un serveur |
| `/online` | tous les participants, un par ligne |
| `/whois dl2abc` | indications sur un participant |
| `/notify +dl2abc` | prévient quand la station apparaît |
| `/filter +dl3abc` | masque ses contributions, `-` les affiche de nouveau |

## Messages {#messages}

| Commande | Effet |
|---|---|
| `/msg dl2abc text` | message privé |
| `/msg #9 text` | à un autre canal que vous avez rejoint |
| `/query dl2abc` | tout ce qui suit seulement à cette station, `/query` y met fin |
| `/all text` | à tous les canaux que vous avez rejoints |
| `/me takes it down` | description d’une action |
| `/away dinner` | vous signale absent, `/away` y met fin |

Les messages privés ne le sont que dans le convers. Par radio, tout le monde peut les lire.

## Modes d’un canal {#modes}

Quiconque ouvre un canal à partir de 1 en est l’opérateur. `/mode` affiche les modes, `/mode +pt` les active, `/mode -p` les annule.

| Mode | Signification |
|---|---|
| `p` | accès sur invitation seulement |
| `t` | seuls les opérateurs fixent le sujet |
| `m` | seuls les opérateurs écrivent |
| `s` | numéro caché aux personnes extérieures |
| `i` | canal invisible aux personnes extérieures |
| `l` | seulement sur ce serveur |

`/mode o dl2abc` nomme un autre opérateur.

## Présentation {#display}

| Commande | Effet |
|---|---|
| `/width 0` | laisser le retour à la ligne au terminal, sinon nombre de colonnes |
| `/charset utf8` | jeu de caractères : `iso`, `ibm`, `utf8` ou `ascii` ; pour Paxon, `iso` convient |
| `/verbose` | afficher ou non les arrivées et les départs |

::: since 4.0.4070
`/width` et `/charset` valent pour tout le nœud : à l’[invite](page:paxnet-visitor#others) et dans la BBS, ce sont `WIDTH` et `CHARSET`.
:::

::: since 4.0.4066
Paxon affiche de la même façon le convers de tous les nœuds : le texte d’un message commence toujours après 10 caractères, y compris
dans les lignes suivantes et après les indicatifs courts.
:::

::: since 4.0.4069
Paxon affiche vos propres lignes comme le serveur affiche celles des autres : avec deux-points après l’indicatif ou, dès qu’une ligne
arrive sans, sans deux-points.
:::

## Réseau et serveur {#net}

| Commande | Sortie |
|---|---|
| `/hosts` | serveurs du réseau avec temps de parcours et nombre de participants |
| `/hosts db0def` | chemin vers un serveur |
| `/links` | liaisons de ce serveur |
| `/sysinfo db0abc` | indications de l’exploitant |
| `/time`, `/uptime`, `/version` | heure, durée de fonctionnement et version du serveur |
| `/beep` | signal sonore de test |
| `/help` | liste des commandes |

Les exploitants d’un réseau décident des numéros qui y sont d’usage.
