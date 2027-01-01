Cette page met en place un nœud avec un canal d’utilisateurs. Les voisins et les autres fonctions suivent dans les pages suivantes.

## Prérequis {#needs}

- Au moins un [périphérique adapté](page:paxnet-overview#channels), configuré et prêt à fonctionner.
- Un indicatif pour le nœud. Les indicatifs avec SSID enregistrés comme propres sous **Outils › Paramètres** restent au terminal ; PaxNet
  ne les accepte pas.

## Activer {#switch-on}

1. Choisissez **Outils › PaxNet**.
2. Sous **Indicatif (sans SSID)**, saisissez l’indicatif, par exemple `DB0XYZ`.
3. Avec **SSID de** et **à**, fixez la plage à laquelle le nœud répond. Il s’annonce avec le premier SSID.
4. Cochez **Activer PaxNet**.
5. Sous **Canaux**, vérifiez sur quels canaux PaxNet travaille et si **Ouvert aux utilisateurs** y est coché.
6. Cliquez sur **OK**.

![PaxNet avec indicatif, plage de SSID et mot de passe sysop](scene:paxnet)

Le dialogue affiche l’état « Prêt - DB0XYZ » dès que le nœud fonctionne.

::: tip
Prévoyez une plage de SSID large. Avec les voisins directs, le [convers](page:convers-partners#call) occupe un deuxième SSID, une
[BBS](page:paxnet-local) peut en recevoir un autre. FlexNet annonce toute la plage comme une seule destination.
:::

## Essayer {#test}

Dans le dialogue **Connecter**, PaxNet apparaît comme un canal à part, « PaxNet ».

1. Choisissez **Connexion › Connecter**, « PaxNet » comme canal et l’indicatif du nœud comme station.
2. À l’invite `=>`, `PARMS` affiche les ports avec leurs compteurs, `HELP` les commandes.
3. Vérifiez la connexion depuis l’extérieur, par radio ou depuis une seconde station.

Sur ce canal, vous êtes [sysop](page:paxnet-sysop#local) sans mot de passe. Il mène aussi à travers le nœud : comme station, vous pouvez
indiquer toute destination que PaxNet connaît.

## Accueil et textes {#texts}

La page **Textes** contient :

| Champ | Usage |
|---|---|
| **Accueil** | figure dans la première ligne, après « PaxNet » et la version |
| **Réponse à INFO** | emplacement, fréquences, exploitant |
| **Réponse à AKTUELL** | nouveautés |
| **Réponse à HELP** | vide : liste des commandes |

L’accueil doit rester court ; il est émis à chaque connexion. Les champs ne coupent les longues lignes qu’à l’affichage ; les fins de ligne
et les lignes vides sont émises telles que saisies.

## Commandes propres {#commands}

::: since 4.0.4060
La page **Commandes** contient des commandes de l’invite qui connectent à une station donnée, par exemple la BBS ou le DX-Cluster, une par
ligne, `nom [port:]indicatif [digipeaters]` :

| Ligne | Effet |
|---|---|
| `DX DB0ABC-6` | `DX` connecte comme `C DB0ABC-6` |
| `M -8` | `M` connecte comme `C -8` au SSID 8 du nœud, voir [BBS](page:paxnet-local#own-ssid) |
| `BOX 2:DB0MBX-8 DB0DIG` | sur le port 2 via le digipeater DB0DIG |

- Le nom comporte au plus 12 lettres et chiffres et peut être abrégé.
- Il passe avant les abréviations des commandes intégrées : si `M` mène à une autre BBS, celle du nœud reste accessible par `MA`.
- Les commandes intégrées en toutes lettres ainsi que `C`, `H`, `Q` et `SY` sont exclues.
- `HELP` énumère les commandes propres tant que **Réponse à HELP** est vide.
- Par radio, le sysop les modifie avec `READ M` et `WRITE M`.
:::

## Paramètres {#settings}

| Réglage | Signification |
|---|---|
| **SSID de**, **à** | SSID du nœud, 0 à 15 |
| **Déconnecter après** | minutes sans trafic avant la déconnexion d’un utilisateur, 0 = jamais par défaut |
| **Connexions par station** | connexions simultanées d’une station, 16 par défaut, 0 = illimité |
| **Mot de passe sysop** | au moins 20 caractères, voir [Sysop](page:paxnet-sysop#password) |

## Dépannage {#trouble}

« Aucun indicatif propre indiqué pour PaxNet »
:   Le champ **Indicatif (sans SSID)** est vide ou ne contient pas d’indicatif valable.

Les stations qui appellent ne reçoivent aucune réponse
:   Le nœud ne répond qu’aux SSID de la plage. Vérifiez aussi l’état du périphérique et le [moniteur](page:monitor).

Les stations reçoivent un `DM`
:   **Ouvert aux utilisateurs** n’est pas coché sur ce canal, la station figure dans la [liste de blocage](page:paxnet-operation#blocked),
    ou elle a atteint le nombre de connexions autorisé.

Le terminal répond à la place de l’invite
:   L’indicatif avec ce SSID figure en même temps parmi les indicatifs propres de Paxon.
