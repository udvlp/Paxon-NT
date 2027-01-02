Le sysop modifie les paramètres du nœud à l’invite, y compris par radio. Les commandes correspondent en grande partie à celles de FlexNet.

## Mot de passe {#password}

Sous **Outils › PaxNet**, saisissez un **Mot de passe sysop** d’au moins 20 caractères, de préférence plus de 40 caractères aléatoires. Un
mot de passe plus court désactive l’accès de l’extérieur. Il ne peut pas être modifié par radio.

## Identification {#login}

```
=>sysop
DB0XYZ> 6 9 7 23 16
```

Les nombres sont des positions dans le mot de passe, comptées à partir de 1. La réponse contient les caractères à ces positions, dans cet
ordre et sans espace ; un texte quelconque peut se trouver avant et après, la ligne ayant 80 caractères au plus. En cas de succès,
le nœud répond `*** ok` ; en cas d’échec, seule l’invite apparaît. `MODE` montre si l’identification est encore valable.

Paxon répond lui-même à la demande si un mot de passe de type **Sysop** avec la méthode `BayCom` est enregistré pour la station, voir
[Mots de passe](page:passwords).

Après trois réponses fausses, la station est bloquée pendant 60 minutes sur ce port. `*** not possible` signifie un blocage ou l’absence
de mot de passe. L’identification vaut jusqu’à la fin de la connexion.

::: warning
Tout ce qui est transmis peut être lu. Chaque identification dévoile cinq caractères du mot de passe, et un indicatif d’expéditeur peut
être falsifié. Après l’identification, tout ce qui arrive sur cette connexion passe pour venir du sysop : quiconque émet sous le même
indicatif peut y glisser des commandes. Utilisez un mot de passe long et aléatoire pour ce seul nœud, et changez-le après de nombreuses
identifications.
:::

## Exploitant devant l’ordinateur {#local}

Par le canal « PaxNet » du dialogue **Connecter** et avec `paxon-core --node`, vous êtes sysop sans mot de passe. Les modifications y
prennent effet immédiatement et sans confirmation.

## Commandes {#commands}

| Commande | Effet |
|---|---|
| `MY DB0XYZ 0 9` | indicatif et plage de SSID |
| `L 2 DB0ABC` | inscrire un voisin, ligne comme sur la page [Voisins](page:paxnet-neighbours#add) |
| `L - 2 DB0ABC` | retirer un voisin |
| `MODE` | ports avec propriétés et TXDELAY |
| `MODE 1 +mk` | redéfinir les propriétés du port 1 ; ce qui n’est pas cité est désactivé |
| `P N 2 5` | le port 5 reçoit le numéro 2 |
| `P I 30` | minutes avant la déconnexion des utilisateurs inactifs, comme `SET TIMEOUT` |
| `P T 25 1` | TXDELAY du port 1, en 10 ms |
| `SET ALIAS GIESS` | alias dans NET/ROM |
| `SET HORIZON 3000` | horizon, de même `NODES`, `CONNECTS`, `TIMEOUT` |
| `READ I` | afficher un texte ou une liste |
| `WRITE I` | remplacer un texte ou une liste |
| `KILL 12` | couper une connexion, numéro donné par `USERS` |
| `RESET 2 DB0ABC` | rétablir la liaison avec le voisin |
| `COMMIT` | conserver les modifications à l’essai (jusqu’à 4.0.4073 `OK`) |

Après l’identification, `H` énumère aussi ces commandes.

Caractères pour `MODE` : `+` PaxNet activé sur le port, `-` désactivé, `a` trouver lui-même les voisins FlexNet, `m` maître DAMA, `n`
`NODES`, `k` nœuds seulement, `p` réservé à PaxNet.

::: since 4.0.4066
Sur les canaux avec la propriété [accès seul](page:paxnet-ports#access), seuls `+` et `-` s’appliquent.
:::

Après `P T`, le port redémarre ; ses connexions se terminent alors.

Un port par lequel vous êtes connecté ne redémarre ou ne disparaît que 10 secondes après la réponse, pour qu’elle vous parvienne encore,
tout autre aussitôt (jusqu’à la version 4.0.4074, tout port en service au bout de 20 secondes). Si vous arrivez par NET/ROM, chaque port en
service attend.

::: since 4.0.4060
| Commande | Effet |
|---|---|
| `MONITOR` | affiche les trames de tous les ports jusqu’à une ligne vide |
| `MONITOR 1 DL*` | seulement le port 1 et les indicatifs correspondant au motif ; plusieurs ports sont possibles |

`TRACE` fait la même chose. Le nœud n’affiche pas les trames de votre propre connexion ni celles des connexions d’autres sysops qui
utilisent eux aussi `MONITOR`, même sur un autre nœud de la fréquence, car chaque ligne en provoquerait de nouvelles. Par NET/ROM, vous ne
voyez pas les liaisons entre nœuds NET/ROM. Si la liaison ne suit pas, des lignes sont omises : `*** 12 frames lost`.
:::

::: since 4.0.4065
| Commande | Effet |
|---|---|
| `PING 1:DB0ABC` | cinq trames TEST à une station et le temps des réponses en ms, jusqu’à une ligne saisie ; sans port, le nœud choisit le chemin comme avec `CONNECT` |
| `CAL 2 5` | le port 2 émet pendant 5 minutes un signal de test pour régler l’excursion, une minute sans indication, 60 au plus ; `CAL 2 0` y met fin |
| `TALK * Redémarrage à 20 h` | envoie une ligne à tous ceux qui sont au prompt et dans le convers |
| `STAT R` | remet à zéro les compteurs de `STAT` et `PARMS` ; `STAT` indique ensuite depuis quand ils tournent |
| `P P 63 1` | persistance du port 1, 0 à 255 |
| `P W 10 1` | slottime du port 1, en 10 ms |
| `RESET 2` | ferme le port 2 et le rouvre, par exemple quand le TNC est bloqué |
| `MODE` | affiche aussi la persistance, le slottime et l’état : `ok`, `starting`, `down` avec la durée de la panne, ou le temps restant avant le redémarrage |

`CAL` est disponible pour 6PACK, SRP, PR430 et le soundmodem, qui émet `Mark` et `Space` en alternance, voir
[Calibrer](page:devices#calibrate). Pendant ce temps, les connexions du port sont suspendues, la vôtre comprise.

Ce qui vaut pour `P T` vaut aussi pour `P P` et `P W`. `RESET 2` met fin lui aussi aux connexions du port. Si ce port est votre seul accès
au nœud, un redémarrage manqué vous enferme dehors.
:::

::: since 4.0.4074
`P T`, `P P` et `P W` prennent effet aussitôt et sans redémarrage ; les connexions sont conservées. Seuls un modem AATiS et un TNC avec
IPKISS redémarrent.

| Commande | Effet |
|---|---|
| `ATTACH 16 AXUDP 192.0.2.1 L1234 D2345 DB0ABC` | port 16 par AXUDP vers cette adresse : port UDP local 1234, distant 2345, nom DB0ABC |
| `ATTACH 17 AXIP node.example.org` | port 17 par AXIP |
| `ATTACH 18 IPKISS 192.0.2.9` | port 18 par IPKISS vers un TNC ; suivi de `AXIP` : directement sur IP, de `NOCRC` : le TNC n’envoie pas de somme de contrôle |
| `ATTACH 3 6PACK /dev/ttyUSB0 38400 K1 2m` | port 3 avec un TNC 6PACK sur ce port série : 38400 bauds, TNC 1 de l’anneau, nom 2m |
| `ATTACH 4 KISS COM3 9600` | port 4 avec un TNC KISS |
| `ATTACH 5 DIREWOLF localhost` | port 5 par Direwolf sur le même ordinateur |
| `ATTACH` | les ports que `ATTACH` peut créer, chacun sous forme de ligne à saisir |
| `ATTACH ?` | ports série de l’ordinateur et ports qui les utilisent |
| `DETACH 16` | supprime le port 16 |

| Périphérique | Options après le port série ou l’adresse |
|---|---|
| `6PACK`, `SRP` | vitesse, `K` : numéro du TNC dans l’anneau |
| `KISS` | vitesse, `K` : port KISS, `SMACK`, `RMNC` ou `NOCRC` : somme de contrôle |
| `TNC7MULTI` | vitesse, `R` : vitesse sur le canal |
| `PR430` | aucune |
| `AATIS` | `AS296` ou `AS607` au lieu du port série, facultatif ; vitesse sur le canal |
| `DIREWOLF`, `AGWPE` | `D` : port TCP, `K` : canal radio |

Les options et le nom sont facultatifs ; sans indication, les ports UDP sont 10093 pour AXUDP et 93 pour IPKISS. Si le numéro est déjà pris,
le port reçoit les nouvelles valeurs et conserve celles qui ne sont pas citées, son numéro et ses voisins. Un nouveau port fonctionne
aussitôt. Un port en service redémarre ou disparaît ; ses connexions prennent fin. Par radio, les deux commandes sont d’abord [à
l’essai](page:paxnet-sysop#trial). Après `DETACH`, les voisins restent inscrits pour ce numéro ; `L -` les supprime.

Sous Linux, le service a besoin de [droits](page:paxnet-headless#rights) pour AXIP et IPKISS, qui ne s’accordent que sur l’ordinateur.
Configurez-les avant le premier `ATTACH` : sans eux, le port est bien inscrit mais ne fonctionne pas, et `MODE` affiche `down`.

Un autre TNC du même anneau, ou un autre port KISS du même TNC, reprend la vitesse et les autres valeurs du premier. TXDELAY, persistance et
slottime se règlent avec `P T`, `P P` et `P W`. Le soundmodem, les TNC en hostmode, les modems PACTOR, FlexNet et AXUDP pour utilisateurs se
configurent sur l’ordinateur.
:::

## Textes et listes {#texts}

| Code | Contenu |
|---|---|
| `C` | accueil |
| `I`, `A`, `H` | réponses à `INFO`, `AKTUELL`, `HELP` |
| `B` | balises |
| `S` | chemins de recherche pour `FIND` |
| `T` | canaux d’un même émetteur |
| `V` | partenaires du convers |
| `X` | liste de blocage |

::: since 4.0.4060
`M` désigne les [commandes propres](page:paxnet-setup#commands) du nœud. Leurs modifications s’appliquent aussitôt.
:::

::: since 4.0.4069
`R` contient les rubriques de la [BBS](page:paxnet-mailbox#setup), une par ligne sous la forme `nom [jours] [S] description`. Les modifications
s’appliquent aussitôt.
:::

`WRITE` accepte des lignes jusqu’à `/EX`. `/AB` abandonne la saisie. Un texte peut compter 8000 caractères.

## Modifications à l’essai {#trial}

Par radio, ce qui pourrait exclure le sysop ne vaut d’abord que 10 minutes :

```
=>l 1 db0def >
*** ok, on trial for 10 min: reconnect and enter SYSOP and COMMIT to keep it
```

1. Déconnectez-vous, puis reconnectez-vous au nœud.
2. Identifiez-vous avec `SYSOP`.
3. Entrez `COMMIT` (jusqu’à 4.0.4073 `OK`) ; la réponse est `*** kept`.

Sans `COMMIT`, PaxNet rétablit l’état précédent à l’expiration du délai. `SET TIMEOUT`, les textes, les balises, les chemins de recherche et
les partenaires du convers prennent effet immédiatement.

::: since 4.0.4074
| Commande | Effet |
|---|---|
| `PENDING` | affiche les modifications à l’essai sous forme de lignes à saisir, avec l’indicatif du sysop, et le temps restant |
| `ROLLBACK` | rétablit aussitôt l’état précédent, même sans nouvelle connexion |

Si le port par lequel vous êtes connecté doit redémarrer ou disparaître pour `ROLLBACK`, cela se fait après 10 s ; d’ici là, PaxNet
n’accepte aucune modification à l’essai.
:::

## Journal {#log}

Les identifications et les modifications figurent avec l’indicatif dans le journal `paxon-core.log`.
