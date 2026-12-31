::: since 4.0.4069
PaxNet a sa propre BBS. Elle est locale : les messages restent au nœud, il n’y a pas de store and forward. Elle s’utilise comme DieBox, ses
textes sont en anglais. Une autre BBS peut aussi être [rattachée](page:paxnet-local), même en plus.
:::

## Accès {#enter}

`MAILBOX` à l’invite du nœud mène à la BBS, en abrégé `M` ou `MAIL`, `BBS` également. Si elle a son propre SSID, une connexion vers celui-ci suffit, à l’invite `C -7`.

```
=>mail

DB0XYZ Mailbox  Logins: 12
Hello Tom, last login 28.12.26 19:40
1 new message for you, 1 on boards

() DL1ABC de DB0XYZ>c

    #  Call   File    Nr. Date     @MBX   Bytes #LT Title
    1  DL2XYZ > ALL.....1 30.12.26 DB0XYZ  1204 090 Nouvelle antenne
    2  DL2XYZ > DL1ABC..4 30.12.26 DB0XYZ   412 180 Rendez-vous vendredi

() DL1ABC de DB0XYZ>r dl1abc 4
```

Si du courrier attend, le nœud le signale à la connexion et, tant que vous êtes à l’invite, à chaque nouveau message :
`*** 1 new message for you, MAIL shows it`

- La première lettre d’une commande suffit, `;` sépare plusieurs commandes sur une ligne.
- Une ligne vide interrompt une longue sortie.
- Paxon reconnaît les listes : les messages peuvent y être [marqués](page:mailbox#mark).

## Lire {#read}

| Commande | Effet |
|---|---|
| `CHECK` | les nouveautés depuis le dernier `QUIT`, la plus récente en premier |
| `C 10`, `C 2-`, `C 3-7` | compté à partir du message le plus récent, 50 lignes au plus |
| `C < antenne` | avec ce texte dans l’expéditeur, la rubrique ou le titre |
| `LIST` | messages qui vous sont adressés ou de la rubrique actuelle |
| `L ALL 20-` | rubrique ALL à partir du numéro 20 |
| `L ALL < texte` | avec ce texte dans l’expéditeur ou le titre ; `L ALL + < texte` cherche dans les messages eux-mêmes |
| `READ` | tous les messages qui vous sont adressés ou de la rubrique actuelle |
| `R ALL 12` | numéro 12 de la rubrique ALL ; suivi de `+` avec toutes les indications, de `&2000` à partir de l’octet 2000 |
| `DIR` | rubriques avec la durée de vie en jours ; `DIR ALL` affiche le nombre de messages, `DIR INFO` les descriptions |

`LIST`, `READ` et `ERASE` font de la rubrique nommée la rubrique actuelle ; elle figure alors entre parenthèses dans l’invite, et `R 3-5`
suffit. Les plages sont `7`, `3-9`, `20-` et `-5`.

## Écrire {#send}

| Commande | Effet |
|---|---|
| `S DL1ABC Rendez-vous vendredi` | `SEND` : message personnel à DL1ABC |
| `S ALL Nouvelle antenne` | message à tous dans la rubrique ALL |
| `S ALL #7 Field day` | de même, pour 7 jours au plus |
| `REPLY` | réponse à l’expéditeur du dernier message lu ; `REP ALL 12` répond à celui-ci |
| `ERASE` | efface tous les messages qui vous sont adressés, ou les vôtres dans la rubrique actuelle ; `E ALL 12` seulement celui-ci |
| `UNERASE` | rétablit ce que vous avez effacé depuis le dernier nettoyage |
| `T ALL 12 > VENTE` | `TRANSFER` : déplace un de vos messages vers une autre rubrique ou vers un indicatif |

Sans titre, la BBS le demande. Le texte se termine par Ctrl+Z ou par une ligne contenant seulement `***END`. Il n’est enregistré que lorsque la
BBS l’annonce : `Message stored: DL1ABC 4, 412 bytes.` Si la connexion se rompt avant, le message est perdu.

À la place du texte, la BBS accepte un fichier en AutoBIN et le restitue de même à la lecture, voir
[Envoyer des fichiers](page:send-files). `7Plus` passe comme texte ordinaire.

::: warning
Dans la BBS, seuls l’expéditeur, le destinataire et le sysop voient un message personnel. Par radio, il passe en clair, et personne ne
vérifie les indicatifs : rien de confidentiel n’y a sa place.
:::

## Autres commandes {#others}

| Commande | Effet |
|---|---|
| `NAME Tom` | nom pour le message de bienvenue |
| `USERS` | stations dans la BBS ; `U DL2XYZ` affiche la dernière visite |
| `MSG DL2XYZ Bonjour` | une ligne à une station qui se trouve dans la BBS ou à l’invite du nœud |
| `INFO` | texte de l’opérateur |
| `HELP` | liste des commandes ; `H READ` en explique une |
| `QUIT` | quitte la BBS ; tout est considéré comme vu |
| `BYE` | la quitte aussi, mais ce qui est nouveau le reste |

Après une connexion au SSID de la BBS, `QUIT` et `BYE` déconnectent ; sinon ils ramènent à l’invite du nœud.

::: since 4.0.4070
| Commande | Effet |
|---|---|
| `USERS *` | toutes les connexions du nœud, comme `USERS` à son invite |
| `VERSION` | version du nœud |
| `CONVERS 7` | quitte la BBS comme `QUIT` et passe dans le [convers](page:convers), ici sur le canal 7 |
| `WIDTH 60` | colonnes de votre écran : les listes y sont raccourcies |
| `CHARSET utf8` | jeu de caractères de votre écran, pour les lignes de `MSG` ; les messages restent tels qu’ils ont été écrits |

Ces mots ne valent qu’écrits en entier, de même que `EXIT` comme `QUIT`, `TALK` comme `MSG` et `WHO` comme `USERS` ; un `/` devant eux ne
gêne pas. `WIDTH` et `CHARSET` valent pour [tout le nœud](page:paxnet-visitor#others). Le numéro peut suivre directement la lettre :
`R12`, `L5-9`, `E3`.

La BBS répond sous la forme de l’[invite](page:paxnet-visitor#prompt). `HELP` et la réponse à une ligne vide montrent quelles lettres
d’une commande suffisent.
:::

## Configurer {#setup}

1. Choisissez **Outils › PaxNet** et la page **BBS**.
2. Cochez **Activer la BBS**.
3. Saisissez les rubriques.
4. Cliquez sur **OK**.

![La page « BBS » avec trois rubriques](scene:mailbox-settings)

Chaque ligne est une rubrique, `nom [jours] [S] description` :

| Ligne | Effet |
|---|---|
| `ALL 90 Tout pour tous` | les messages restent 90 jours, ce qui est aussi la valeur par défaut |
| `SYSOP 0 S Du sysop` | ils restent sans limite, et seul le sysop y écrit |

Le nom compte au plus 8 lettres, chiffres, `-` et `_` et ne doit pas être un indicatif. Les utilisateurs ne créent pas de rubriques.

| Réglage | Signification |
|---|---|
| **SSID propre** | SSID de la plage de PaxNet qui mène directement à la BBS ; le premier reste au nœud. Une station avec `LOCAL` sous le même SSID est prioritaire |
| **Garder les lus**, **Garder les non lus** | jours pendant lesquels les messages personnels restent, 0 = sans limite |
| **Taille d’un message** | en ko, de 1 à 1000 |
| **Messages par station et jour** | ce qu’une station peut écrire en 24 heures, 0 = sans limite |
| **Taille totale** | en Mo ; une fois atteinte, la BBS n’accepte plus rien |

PaxNet supprime chaque jour après 4 heures ce qui est expiré ou effacé. Le nombre de messages figure dans
l’[état de PaxNet](page:paxnet-operation#status). Une [balise](page:beacon-aprs#variables) avec la variable `%M` nomme les stations qui ont du
courrier.

## Sysop {#sysop}

Qui s’est identifié au nœud comme [sysop](page:paxnet-sysop) l’est aussi dans la BBS ; `SYSOP` y identifie également. Le sysop lit et efface
tout.

| Commande | Effet |
|---|---|
| `D USER` | utilisateurs de la BBS |
| `SETL ALL 3-5 #30` | `SETLIFETIME` : ces messages restent 30 jours, avec `#0` sans limite |
| `KILL DL1ABC` | supprime une station avec tous les messages venant d’elle ou à son adresse |

Les rubriques se modifient à l’invite du nœud avec `READ R` et `WRITE R`.

## Dépannage {#trouble}

`*** no such board`
:   Cette rubrique n’existe pas. `DIR` affiche celles qui existent.

`*** a local mailbox: nothing goes on to`
:   Le destinataire est suivi de `@` et d’une autre BBS. Rien n’y est transmis, et rien n’a été enregistré.

`*** the mailbox is full`
:   **Taille totale** est atteinte.

La connexion au SSID de la BBS mène à l’invite
:   La BBS est désactivée, ou un autre SSID figure sous **SSID propre**.
