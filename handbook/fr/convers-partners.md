Un partenaire est le serveur convers d’un autre nœud. Par la liaison, les deux serveurs échangent les participants, les sujets et les
textes de tous les canaux.

![Trois serveurs reliés et un second chemin qui formerait une boucle](drawing:convers)

## Inscrire des partenaires {#add}

Convenez de la liaison avec l’exploitant de l’autre côté et inscrivez-la sous **Outils › PaxNet**, page **Convers**, une ligne par
partenaire :

![Deux partenaires, l’un par AX.25 et l’autre par TCP](scene:convers-partners)

| Ligne | Liaison |
|---|---|
| `DB0ABC` | par AX.25, PaxNet choisit le chemin comme pour une connexion |
| `2:DB0NET DB0DIG` | sur le port 2 via le digipeater DB0DIG |
| `convers.example.org:3600` | par TCP ; 3600 sans indication de port |

Le sysop inscrit aussi des partenaires dans le convers : `/links + 2:DB0ABC` et `/links - DB0ABC`.

## Indicatif de la liaison {#call}

Entre voisins directs, la connexion pour FlexNet ou NET/ROM existe déjà. Le convers a besoin d’une seconde paire d’indicatifs : PaxNet
utilise le SSID libre le plus élevé de sa plage. **SSID de** et **à** doivent donc couvrir au moins deux SSID. L’autre côté voit la
connexion venir de cet indicatif.

## L’autre côté {#other-side}

| Logiciel | Entrée |
|---|---|
| PaxNet | DB0XYZ comme partenaire ; les deux côtés appellent, la seconde liaison est abandonnée |
| (X)NET | DB0XYZ comme liaison dans le serveur convers ; éprouvé par AX.25 dans les deux sens |
| conversd | serveur `db0xyz` comme liaison autorisée ; éprouvé par TCP |

Par TCP, c’est toujours PaxNet qui établit la connexion ; il n’en accepte pas lui-même. Deux nœuds PaxNet se relient donc par AX.25, par
exemple sur une liaison AXUDP. Le nom du serveur est l’indicatif en minuscules.

## Structure du réseau {#topology}

Entre deux serveurs, il ne doit y avoir qu’un seul chemin. Si PaxNet détecte une boucle, il coupe la liaison et ne réessaie qu’après 30
minutes. Un chemin de secours ne peut donc pas être inscrit en parallèle ; en cas de panne, modifiez la ligne.

## Comportement {#behaviour}

- PaxNet appelle un partenaire 15 secondes après le démarrage ; en AX.25, l’un des deux côtés n’appelle qu’après 75 secondes, pour que les
  connexions ne se croisent pas.
- Après un échec, l’essai suivant a lieu au bout de 75 secondes ; l’intervalle double jusqu’à une heure.
- Les partenaires sont admis indépendamment de **Ouvert aux utilisateurs**.
- Les liaisons par TCP sont rétablies après un redémarrage.

## Dépannage {#trouble}

`/links` montre l’état des liaisons, et au sysop aussi les partenaires sans liaison.

La liaison ne s’établit pas
:   Vérifiez le chemin par une connexion au partenaire depuis l’invite. Par TCP, l’autre côté refuse peut-être un serveur inconnu.

Le partenaire apparaît comme utilisateur à l’invite
:   L’entrée manque d’un côté.

La liaison avec un voisin direct ne se fait pas
:   PaxNet n’a qu’un SSID, ou tous les autres sont occupés par `LOCAL`.

La liaison est coupée peu après, suivie de 30 minutes de pause
:   Il existe un second chemin vers le même serveur. `/hosts db0abc` le montre.
