Touches, [dossiers et fichiers](page:reference#files) et [options de la ligne de commande](page:reference#command-line). Sous macOS, `Cmd`
correspond à la touche `Ctrl`.

## Canaux {#channels}

| Touche | Effet |
|---|---|
| `F1` à `F10` | canaux 1 à 10 |
| `Maj` et `F1` à `F10` | canaux 11 à 20 |
| `Ctrl` et `F1` à `F10` | canaux 21 à 30 |
| `F12` | moniteur et stations entendues |
| `Échap` | ligne de commande : `c DB0XYZ` connecte, `d` déconnecte |

## Zone de saisie {#input}

| Touche | Effet |
|---|---|
| `Entrée` | envoie la ligne où se trouve le curseur |
| `Ctrl` et `Entrée` | nouvelle ligne, sans envoyer |
| `Ctrl`, `Maj` et `Entrée` | envoie la ligne sans CR final |
| `Ctrl` et `1` à `9` | envoie le texte prédéfini 1 à 9 |
| `Ctrl`, `Maj` et `1` à `0` | insère le texte prédéfini 1 à 10 dans la zone de saisie |

## Console {#output}

| Touche | Effet |
|---|---|
| `Tab` | de la console à la zone de saisie |
| `Maj` et `Tab` | de la zone de saisie à la console |
| `Page préc.`, `Page suiv.` | une page en arrière ou en avant |
| `Ctrl` et `Page préc.`, `Page suiv.` | une ligne en arrière ou en avant |
| `Ctrl` et `Origine`, `Fin` | au début ou à la fin |
| `Ctrl` et `F` | rechercher |
| `Ctrl` et `G` | poursuivre la recherche |
| `Ctrl` et `+`, `-` | police plus grande ou plus petite |
| `Ctrl` et `0` | taille de police réglée |
| `Ctrl` et `E` | écho local activé ou désactivé |
| `Ctrl` et `H` | affiche des indications sur la connexion |

## Listes de BBS {#mailbox}

| Touche | Effet |
|---|---|
| `F11` | à la dernière liste, une seconde fois : à la fin |
| `R` ou barre d’espace | marquer le message pour lecture |
| `E` | marquer le message pour suppression |
| `Entrée` | envoyer les commandes pour les marques |
| `Ctrl` et `Flèche haut`, `Flèche bas` | liste précédente ou suivante |

## Modifier du texte {#edit}

| Touche | Effet |
|---|---|
| `Ctrl` et `C` | copier |
| `Ctrl` et `X` | couper |
| `Ctrl` et `V` | coller |
| `Ctrl` et `A` | tout sélectionner |

## Dans les dialogues {#dialogs}

| Touche | Où | Effet |
|---|---|---|
| `F1` à `F12` | **Connecter** | choisit le canal radio |
| `Ctrl` et `Flèche haut`, `Flèche bas` | liste des périphériques | déplace le périphérique |
| `Inser`, `Suppr` | liste des stations | ajoute une station ou la supprime |
| `Entrée` | stations entendues | ouvre **Connecter** avec la station |

::: since 4.0.4058
`F1` ouvre dans le navigateur la page du manuel consacrée au dialogue ou à la page qu’il affiche, **Info › Manuel** le sommaire. Dans
**Connecter** et **Envoyer**, `F1` choisit un canal, comme dans la fenêtre principale.
:::

Les lettres soulignées sont des touches d’accès : `Alt` et `F` ouvre le menu **Fichier**. Elles n’existent pas sous macOS.

::: since 4.0.4064
Les colonnes d’une liste se déplacent en faisant glisser leur en-tête avec la souris ; le trait entre deux en-têtes en change la
largeur. Paxon retient l’ordre.
:::

## Expériences {#experiments}

**Outils › Paramètres › Avancé › Expériences** active des fonctions encore à l’essai. Elles peuvent changer ou être supprimées. Une
expérience vaut pour le core et donc pour toutes ses fenêtres.

Le dialogue indique l’effet de chaque expérience. Une case grisée signifie que le core connecté ne contient pas l’expérience ; le texte en
dessous indique sur quel ordinateur il fonctionne. Quand une expérience est désactivée, **Appliquer** supprime aussi ce qui a été configuré
avec elle.

## Dossiers et fichiers {#files}

Les paramètres et les données se trouvent dans un même dossier :

| Système | Dossier |
|---|---|
| Linux | `~/.config/paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Windows | `%APPDATA%\Paxon` |

| Fichier ou dossier | Contenu |
|---|---|
| `paxon.toml` | indicatifs, périphériques, canaux, textes, dossiers, expériences |
| `client.toml` | affichage, sons, notifications, écran de démarrage, recherche de nouvelles versions |
| `state.toml`, `client.state.toml` | connexions enregistrées, positions des fenêtres, dernières entrées utilisées |
| `paxon.toml.bak` | paramètres d’avant une conversion ou une importation |
| `paxon.toml.broken` | paramètres illisibles ; Paxon repart alors des valeurs par défaut |
| `paxon-cores.toml` | autres ordinateurs sur lesquels travaille ce Paxon, avec leurs clés |
| `paxon-clients.toml`, `paxon-relay.key` | clés des ordinateurs autorisés, clé pour le relais |
| `paxon-mailbox` | messages et utilisateurs de la [BBS de PaxNet](page:paxnet-mailbox) |
| `paxon-paxnet.state` | connexions de PaxNet entre l’arrêt et le démarrage suivant |
| `paxon-convers.toml` | réglages des visiteurs dans le [convers](page:convers) : `/personal`, largeur, jeu de caractères |
| `paxon-axudp-10093.state` | stations de l’[accès utilisateurs AXUDP](page:axudp-users) avec leurs adresses ; au lieu de 10093, son port UDP |
| `Database` | base de données des stations |
| `Station Keys` | clés PGP publiques des stations |
| `Sound` | sons |
| `Text Buffers` | texte des consoles et contenu des zones de saisie |
| `Incomplete Files` | fichiers incomplets pour la reprise |
| `Backups` | état précédant la restauration d’une [sauvegarde](page:backup) |
| `paxon.log`, `paxon-core.log` | journaux, le précédent avec l’extension `.old` |

Les fichiers reçus se trouvent dans le [dossier de réception](page:receive-files#folder). Quittez Paxon avant de modifier des fichiers à
la main.

::: warning
Le dossier contient des mots de passe et des clés en clair. Pour signaler une erreur, ne transmettez que le [paquet de
diagnostic](page:backup#diagnosis).
:::

## Ligne de commande {#command-line}

Options de `paxon` :

| Option | Effet |
|---|---|
| `--config test.toml` | utilise ce fichier de paramètres, par exemple pour un second indicatif |
| `--lang EN` | démarre dans cette langue : `DE`, `EN`, `FR`, `ES`, `IT`, `PT` ou `NL` |
| `--import-registry` | importe de nouveau les paramètres de [Paxon 3](page:from-paxon3) |
| `--import-reg old.reg` | les importe depuis un export de l’Éditeur du Registre |
| `--version` | affiche la version |

Chaque fichier de paramètres a ses propres fichiers associés, `test.toml` par exemple `test.client.toml`, `test.state.toml` et
`test.client.state.toml`. Avec des fichiers de paramètres différents dans des dossiers séparés, Paxon peut fonctionner plusieurs fois.
Sous macOS, le programme se trouve dans `Paxon.app/Contents/MacOS`.

## Paxon sans fenêtre {#core}

`paxon-core` gère les périphériques et les connexions et est normalement démarré par la fenêtre. L’appel direct est destiné aux
ordinateurs sans interface graphique :

| Option | Effet |
|---|---|
| `--config FILE` | utilise ce fichier de paramètres |
| `--listen ADDRESS` | accepte à cette adresse les liaisons de fenêtres d’autres ordinateurs, port 7040 par défaut |
| `--foreground` | affiche en plus le journal dans le terminal |
| `--install-service`, `--uninstall-service` | installe ou supprime le core comme service |
| `--service-status` | affiche l’état du service |
| `--system`, `--user` | choisit le service du système ou celui de l’utilisateur |
| `--take-data FILE` | transmet au service du système les données de ces paramètres |
| `--replace-data` | remplace les données que le service possède déjà ; elles restent dans le sous-dossier `before <date>` |
| `--setup-paxnet` | configure PaxNet par questions et réponses |
| `--edit` | ouvre les paramètres dans un éditeur et les vérifie avant de les reprendre |
| `--check` | vérifie les paramètres sans les modifier |
| `--list-devices` | énumère les ports série, les modems et les cartes son |
| `--status` | affiche l’état du core en marche ; avec `--json`, lisible par une machine |
| `--node CALLSIGN` | ouvre l’invite de PaxNet comme sysop |
| `--add-client NAME` | crée une clé pour un autre ordinateur ; avec `--qr`, aussi en code QR |
| `--remove-client NAME`, `--clients` | révoque une clé, les énumère toutes |
| `--relay URL` | règle le relais par lequel le core est joignable ; `off` le désactive |
| `--backup FILE` | crée une sauvegarde ; avec `--with-texts`, textes compris, avec `--with-keys`, mots de passe et clés compris |
| `--restore FILE` | restaure une sauvegarde ; avec `--with-keys`, aussi les clés pour d’autres ordinateurs et le relais, seulement si cet ordinateur remplace celui qui a été sauvegardé |
| `--diagnosis FILE` | écrit un paquet de diagnostic |
| `--install-update VERSION` | installe sous Linux cette version, ou la plus récente avec `latest` |
| `--version`, `--help` | affiche la version ou l’aide |

::: since 4.0.4069
`--without-mail` omet les messages de la BBS de PaxNet avec `--backup` et laisse inchangés ceux qui existent avec `--restore`.
:::

::: since 4.0.4060
`--setup-core` demande l’accès pour d’autres ordinateurs, dans le réseau local ou par un relais, et met en place le service, voir
[Serveur et Raspberry Pi](page:server#service). Il porte sur les mêmes paramètres que `--setup-paxnet`.
:::

::: since 4.0.4061
`--self-update` installe la version la plus récente par le core en cours d’exécution, sans droits d’administrateur s’il est le service du
système, voir [Mise à jour](page:server#update). Si aucun core ne tourne, il remplace lui-même une AppImage ou l’application macOS, lance le
programme d’installation sous Windows et exige `sudo` avec les paquets Linux. Il ne met pas à jour un ZIP ou un `tar.gz`.
:::

::: since 4.0.4066
`--check --ports` vérifie les périphériques du core en marche sans émettre et donne le remède pour chaque point, voir
[Vérifier](page:devices#check). La sortie est en anglais, les codes de retour sont ceux de `--status` : 0 sans erreur, 1 avec erreur, 2 sans
core en marche.
:::

::: since 4.0.4071
`paxon-core --api` et `--mcp` relient scripts et agents IA au core en marche, `--files DOSSIER` leur ouvre un dossier pour les fichiers,
`--access FICHIER` mène au core d’un autre ordinateur avec la ligne d’accès contenue dans ce fichier, voir
[Scripts et agents IA](page:scripts).
:::

`--status` et `--node` s’adressent au core en marche de l’utilisateur, sinon à celui du service du système, et n’en démarrent aucun.
`--setup-paxnet` et `--edit` portent sur les paramètres du service du système (macOS : de l’utilisateur), toutes les autres options sans
`--system` sur ceux de l’utilisateur. `--listen` remplace `listen` du fichier de paramètres pour ce démarrage, et durablement avec
`--install-service`. `--install-service --system` redémarre un service déjà en marche.

Les paquets Linux contiennent une page de manuel : `man paxon-core`.

La mise en place d’un ordinateur sans interface graphique est décrite sous [Serveur et Raspberry Pi](page:server) et [PaxNet sans
bureau](page:paxnet-headless).
