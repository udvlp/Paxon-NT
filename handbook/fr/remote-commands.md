Les stations connectées commandent Paxon par des lignes qui commencent par `//` : elles demandent des informations sur la station,
déclenchent une sonnerie ou accèdent à des fichiers partagés. Les commandes autorisées se règlent en général et pour chaque station.

## Exemples {#example}

```
//h                 liste des commandes autorisées
//i                 information sur la station
//ri                sonnerie sur votre ordinateur
//r report.txt      envoyer un fichier
//q                 texte d’au revoir et déconnexion
```

Les réponses commencent par `<Paxon>:`. Majuscules et minuscules sont équivalentes, les commandes peuvent être abrégées.

Les commandes ne sont exécutées que pour les stations de type **Terminal** et celles de type inconnu. Avec les BBS et les digipeaters,
elles restent sans effet, afin que les messages lus ne déclenchent aucune commande. Le type est fixé dans la [base de données des
stations](page:stations#general).

## Liste des commandes {#commands}

| Commande | Abréviation | Effet | Par défaut |
|---|---|---|---|
| `//help` | `//h` | énumère les commandes autorisées | activé |
| `//info` | `//i` | envoie l’information sur la station | activé |
| `//news` | `//ne` | envoie les nouveautés | activé |
| `//name Anna` | `//n` | inscrit le nom dans la base de données des stations | activé |
| `//echo text` | `//e` | renvoie le texte | activé |
| `//rtt` | `//rt` | mesure le temps aller-retour (RTT) | activé |
| `//mheard` | `//mh` | affiche les dix dernières stations entendues | activé |
| `//time` | `//ti` | affiche la date et l’heure, en UTC aussi | activé |
| `//uptime` | `//up` | affiche la durée de fonctionnement du programme | activé |
| `//ring` | `//ri` | déclenche la sonnerie | activé |
| `//version` | `//v` | affiche la version du programme | activé |
| `//comp on` | `//comp` | active la [compression](page:remote-commands#compression) de la connexion, `off` la désactive | activé |
| `//sid` | `//sid` | envoie l’identification du programme (SID) | activé |
| `//binmode` | `//bin` | affiche ou choisit le protocole binaire : `didadit`, `autobin` | activé |
| `//quit` | `//q` | envoie le texte d’au revoir et déconnecte | activé |
| `//disconnect` | `//dis` | déconnecte sans texte d’au revoir | activé |
| `//sys` | `//sys` | identification comme sysop, nécessaire pour `//delete` | activé |
| `//dir` | `//dir` | énumère le contenu du dossier partagé | désactivé |
| `//cd folder` | `//cd` | change de sous-dossier | désactivé |
| `//read file` | `//r` | envoie un fichier | désactivé |
| `//delete file` | `//del` | supprime un fichier, seulement après `//sys` | désactivé |
| `//cstatus` | `//cs` | affiche les connexions établies | désactivé |
| `//activity` | `//ac` | affiche le temps écoulé depuis la dernière saisie | désactivé |

::: since 4.0.4074
Si vous avez établi vous-même la connexion, `//echo` place `> ` devant le texte, sauf s’il commence par `//`. Ainsi, un message lu dans une
BBS non reconnue ne peut y déclencher aucune commande.
:::

## Compression {#compression}

Avec `//comp on`, vous demandez vous aussi à la station distante de compresser désormais chaque trame I ; Paxon compresse alors les
siennes de même. `//comp off` y met fin. La méthode est celle de TNT et de LinPac et économise environ un tiers sur du texte.

## Autorisations {#allow}

![La page « Télécommande » des paramètres](scene:remote-commands)

*En général*
:   **Outils › Paramètres › Télécommande**

*Par station*
:   **Outils › Stations**, page **Télécommande**, prioritaire sur le réglage général. Une entrée sans SSID peut interdire des commandes
    pour tous les SSID, mais pas les autoriser.

Les textes de `//info`, `//news` et `//quit` figurent sous **Outils › Paramètres › Textes**.

## Accès aux fichiers {#files}

1. Sous **Outils › Paramètres › Fichiers**, indiquez le dossier partagé dans le champ **Télécommande**. Par défaut, c’est « Paxon » dans
   le dossier des documents.
2. Autorisez `dir`, `cd` et `read`, en général ou pour certaines stations.

L’accès se limite à ce dossier et à ses sous-dossiers.

## Identification comme sysop {#sysop}

`//delete` suppose une identification avec `//sys`. Le mot de passe est enregistré pour la station qui doit s’identifier : [Mots de
passe](page:passwords#add), **Type** **Sysop**, **Méthode** `MD5`. L’autre côté a besoin du même mot de passe.

À `//sys`, Paxon envoie un défi de dix chiffres. L’autre côté répond en cinq lignes au plus par le hachage MD5 des chiffres et du mot de
passe ; Paxon le calcule lui-même. Après trois échecs, l’identification est bloquée pour cette connexion.

## Sécurité {#security}

- AX.25 n’authentifie pas les indicatifs. Les autorisations par station ne protègent donc pas contre un indicatif d’expéditeur falsifié.
- Le défi et la réponse de `//sys` sont lisibles sur le canal et permettent des attaques hors ligne. Utilisez un mot de passe long,
  réservé à cet usage.
- Si plus de 100 trames attendent d’être émises, Paxon ignore les commandes suivantes.
