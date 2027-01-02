Cette page décrit PaxNet du point de vue d’un utilisateur. Les commandes suivent le modèle de FlexNet.

## Connexion et invite {#prompt}

On se connecte au nœud comme à toute autre station. Il répond avec sa version, le texte d’accueil et l’invite `=>`.

![Un utilisateur à l’invite de PaxNet, puis vers DB0DEF](scene:paxnet-prompt)

Les commandes peuvent être abrégées, majuscules et minuscules sont équivalentes. En cas d’ambiguïté : `C` = `CONNECT`, `D` =
`DESTINATIONS`, `M` = `MAILBOX`, `MY` = `MYCALL`, `MH` = `MHEARD`, `S` = `STAT`. Une ligne vide rappelle l’invite.

::: since 4.0.4070
L’invite, le [convers](page:convers) et la [BBS](page:paxnet-mailbox) répondent sous la même forme :

- Les messages commencent par `*** `, en minuscules et sans point. Une erreur de syntaxe donne la syntaxe,
  `*** usage: CONVERS [channel]`, un mot inconnu renvoie à l’aide : `*** unknown command XYZ, H for help`.
- Une ligne vide précède chaque invite, et les réponses de plusieurs lignes sont entre deux lignes vides.
- Ce qui arrive sans avoir été demandé (`TALK`, nouveau courrier, une réponse tardive de `FIND`) est isolé entre deux lignes vides ;
  l’invite suit de nouveau.
- Les dates s’écrivent `24.12.26 14:05`, les durées `5m`, `4h05m` ou `3d04h`.
- `HELP` écrit en majuscules les lettres de chaque commande qui suffisent : `MHeard`, `SETSearch`.
- Une ligne vide interrompt une sortie en cours.

Les mots des autres parties valent ici aussi, écrits en entier : `BYE` et `EXIT` comme `QUIT`, `MSG` comme `TALK`, `WHO` comme `USERS`.
Un `/` devant une commande ne gêne pas : `/quit`, `/help`, `/who`.
:::

## Se connecter plus loin {#connect}

| Saisie | Effet |
|---|---|
| `C DB0DEF` | connexion à DB0DEF, PaxNet choisit le chemin |
| `C DB0DEF-5` | avec SSID |
| `C 2:DL2ABC` | directement sur le port 2 |
| `C 2:DL2ABC DB0DIG` | sur le port 2 via le digipeater DB0DIG |
| `C GIESS` | nœud NET/ROM par son alias |
| `C -8` | même indicatif que le nœud, SSID 8 |

::: since 4.0.4060
L’exploitant peut créer des [commandes propres](page:paxnet-setup#commands) qui connectent à une station donnée, par exemple `DX` au
DX-Cluster. `HELP` les énumère.
:::

Sans indication de port, PaxNet cherche le chemin dans cet ordre : destinations de FlexNet, nœuds de NET/ROM, dernières stations
entendues.

Pendant `link setup...`, toute saisie interrompt l’établissement. Quand la destination déconnecte, vous revenez à l’invite :

```
=>c db0net
link setup...
*** connected to DB0NET
...
*** reconnected to DB0XYZ

=>
```

| Message | Cause |
|---|---|
| `*** failure with` | aucune réponse de la destination |
| `*** busy from` | la destination refuse la connexion |
| `*** can't route` | aucun chemin connu |
| `*** no such port` | numéro de port inconnu, voir `PARMS` |
| `*** loop detected` | la destination est le nœud lui-même ou votre propre indicatif, ou le chemin revient en arrière |
| `*** too many digis` | plus de six digipeaters ; le nœud occupe deux des huit champs |
| `Link failure with` | la connexion à la destination est rompue |

## Destinations et chemins {#destinations}

| Commande | Sortie |
|---|---|
| `DEST` | toutes les destinations de FlexNet avec plage de SSID et temps de parcours en 1/10 s |
| `DEST DB0*` | sélection, avec `*` et `?` comme caractères génériques |
| `DEST < DB0ABC` | destinations par le voisin DB0ABC |
| `DEST DB0DEF` | temps de parcours et chemin vers DB0DEF |
| `DEST DB0DEF *` | temps de parcours par chaque voisin |
| `DEST > DB0DEF` | chemin avec le temps de parcours de chaque tronçon |
| `NODES` | nœuds de NET/ROM ; en détail avec `*` |
| `NODES DB0NET` | chemin vers un nœud, aller et retour |
| `LINKS` | voisins avec protocole, nombre de destinations, coût, temps de parcours et état |

```
=>dest db0def
*** DB0DEF (0-3) T=2
*** route: DB0XYZ DB0ABC DB0DEF
```

Le chemin arrive peu après la première ligne, car les nœuds en cours de route le complètent.

## Trouver des stations {#stations}

| Commande | Sortie |
|---|---|
| `MHEARD` | dernières stations entendues, 25 au plus |
| `MHEARD 1 DL*` | seulement le port 1 et les indicatifs correspondants |
| `USERS` | connexions passant par le nœud |
| `FIND DL2ABC` | cherche une station |

`FIND` regarde d’abord parmi les connexions du nœud, dans le convers et parmi les destinations : `*** DL2ABC is connected on port 19`.
Si la station n’y est pas, le nœud l’appelle sur ses chemins de recherche pendant 35 secondes au plus. La réponse indique le port et le
digipeater où se trouve la station, `*** DL2ABC found on port 1 via DB0ABC`, ou quand elle a été entendue pour la dernière fois. Une ligne
vide arrête la recherche.

::: since 4.0.4061
Le convers indique les stations sans SSID. Avec un SSID, `FIND DL2ABC-7`, le nœud poursuit donc la recherche et ne mentionne le convers
que s’il ne trouve pas la station : `*** DL2ABC-7 not found, DL2ABC is in the convers at db0abc`.
:::

::: since 4.0.4060
| Commande | Sortie |
|---|---|
| `SETSEARCH` | chemins de recherche de `FIND` ; le sysop les modifie avec `WRITE S` |
:::

::: since 4.0.4064
| Commande | Sortie |
|---|---|
| `FIND DL2ABC DB0ABC` | cherche la station uniquement chez DB0ABC ; le nœud trouve le chemin comme avec `CONNECT` |
:::

## Autres commandes {#others}

| Commande | Sortie |
|---|---|
| `CONVERS 7` | passe dans le [convers](page:convers), ici sur le canal 7 |
| `INFO`, `AKTUELL` | textes de l’exploitant |
| `PARMS` | ports avec noms, type, connexions, trames et quantité de données |
| `STAT` | durée de fonctionnement et compteurs du nœud |
| `BEACONS` | balises du nœud |
| `MYCALL` | indicatif du nœud |
| `VERSION` | version, système et copyright |
| `SYSOP` | identification du [sysop](page:paxnet-sysop) |
| `HELP` | liste des commandes ou texte de l’exploitant |
| `QUIT` | déconnexion |

::: since 4.0.4063
| Commande | Sortie |
|---|---|
| `HELP FIND` | détails d’une commande, en anglais ; aussi abrégée (`H F`) et pour les commandes propres de l’exploitant |

Le nœud n’explique les commandes du sysop qu’après l’identification.
:::

::: since 4.0.4065
| Commande | Sortie |
|---|---|
| `LINKS *` | depuis quand chaque liaison est établie et ses 16 derniers temps de parcours en 1/10 s, le plus récent en premier |
| `PARMS` | affiche `down` au lieu du nombre de connexions pour un port en panne |
| `PARMS *` | trames I par port : émises et répétées, part sans répétition, reçues et reçues de nouveau, liaisons rompues |
| `TALK DL2ABC Bonjour` | envoie une ligne à DL2ABC ; sans SSID, à tous les SSID |

`TALK` atteint les stations au prompt et dans le convers. Une station connectée plus loin ne reçoit rien, pour que la ligne ne perturbe pas
ses données.
:::

::: since 4.0.4069
| Commande | Sortie |
|---|---|
| `MAILBOX` | mène à la [BBS](page:paxnet-mailbox) du nœud, de même que `BBS` |

Si elle est désactivée, le nœud répond `*** unknown command`.
:::

::: since 4.0.4070
| Commande | Effet |
|---|---|
| `WIDTH 40` | colonnes de votre écran ; en dessous de 80, le nœud coupe ses réponses aux espaces, avec `0` jamais |
| `CHARSET utf8` | jeu de caractères de votre écran : `iso`, `ibm`, `utf8` ou `ascii` ; les lignes de `TALK` arrivent dans celui-ci |

Sans valeur, les deux affichent ce qui vaut, `SET` affiche les deux. Ces réglages valent aussi dans le [convers](page:convers#display) et
pour les listes de la [BBS](page:paxnet-mailbox#others) ; le nœud les retient pour chaque indicatif.

`TALK` arrive sous la forme `*** talk from DL2ABC: Bonjour`. Le nœud prend congé avec `73 de DB0XYZ`.
:::

::: since 4.0.4074
| Commande | Effet |
|---|---|
| `LOGIN` | identification par mot de passe sur un port qui l’exige, par exemple à l’[accès utilisateurs AXUDP](page:paxnet-ports#login) |

Avant cela, le nœud y répond `*** LOGIN first` à `CONNECT`, `CONVERS`, `MAILBOX`, `TALK`, `FIND`, `WIDTH`, `CHARSET`, `SYSOP` et aux commandes
propres à l’exploitant. Le sysop vous donne le mot de passe. La demande est celle de [`SYSOP`](page:paxnet-sysop#login) ; Paxon y répond de
lui-même si un mot de passe de type **Utilisateur** avec la méthode `BayCom` est saisi pour le nœud, voir
[Mots de passe](page:passwords).
:::

Sans trafic, le nœud déconnecte après la durée réglée, jamais par défaut, avec `*** timeout`.
