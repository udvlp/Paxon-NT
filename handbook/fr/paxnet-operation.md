Cette page traite de la surveillance, des balises, des blocages et des redémarrages du nœud.

## État de PaxNet {#status}

**Affichage › État de PaxNet** montre le nœud en marche, y compris celui d’un autre ordinateur.

![Les voisins dans la fenêtre État de PaxNet](scene:paxnet-status)

| Page | Contenu | Action |
|---|---|---|
| **Voisins** | état, temps de parcours dans les deux sens, coût, nombre de destinations | **Rétablir** réinitialise la liaison |
| **Destinations** | tous les nœuds et stations joignables avec coût et voisin | **Rechercher** filtre par indicatif ou alias |
| **Connexions** | utilisateurs à l’invite et connexions en transit | **Déconnecter** met fin à une connexion |

Les coûts de FlexNet et d’INP3 sont des temps de parcours en 1/10 s, le plus petit est le meilleur. Pour NET/ROM figure la qualité avec
`Q`, la plus grande est la meilleure.

::: since 4.0.4069
Si la [BBS](page:paxnet-mailbox) est activée, la ligne au-dessus des pages indique le nombre de ses messages, celui des non lus et sa taille.
:::

## Balises {#beacons}

Les balises du nœud se trouvent sous **Connexion › Balise** : choisissez l’indicatif de PaxNet. Elles se taisent tant que PaxNet est
désactivé. Le texte, l’intervalle et les variables sont décrits sous [Balise et APRS](page:beacon-aprs).

Par radio, le sysop les modifie avec `WRITE B`, une ligne `minutes port destination [digipeaters] :text` par balise :

```
30 1 QST :PaxNet DB0XYZ, JO40AA
```

`*` au lieu du numéro de port émet sur tous les canaux du nœud. `BEACONS` montre la liste à tout utilisateur.

## Liste de blocage {#blocked}

La page **Blocage** sous **Outils › PaxNet** contient des lignes `[port:]pattern [connections]` :

| Ligne | Effet |
|---|---|
| `DL1ABC` | bloqué, tous les SSID, tous les ports |
| `1:DL1ABC` | bloqué sur le port 1 |
| `2:DL* 3` | trois connexions au plus par station sur le port 2 |
| `N0CALL*` | tous les indicatifs qui commencent ainsi |

L’indicatif s’écrit sans SSID. La première ligne qui correspond s’applique. Les voisins inscrits ne sont pas concernés.

## Redémarrage {#restart}

À l’arrêt, PaxNet enregistre les voisins, les utilisateurs et les connexions en transit et les poursuit après le démarrage, si 15 minutes
au plus se sont écoulées. Les stations ne remarquent qu’une pause. Cela vaut aussi pour les mises à jour.

Les liaisons du convers par TCP sont rétablies, les autres seulement si, après une mise à jour, la version annoncée par PaxNet dans le
convers a changé (`pax-4.0`, sans le dernier nombre). C’est la seule façon pour les partenaires d’apprendre la nouvelle. Après un plantage
ou une panne de courant, toutes les connexions sont perdues.

## Journal {#log}

Dans le dossier de données, `paxon-core.log` contient les changements d’état des ports et des voisins, les identifications et les
modifications du sysop. Sous Linux avec systemd, ces lignes figurent aussi dans le journal du système.

## Sauvegarde {#backup}

Les paramètres de PaxNet font partie de la [sauvegarde](page:backup). Le mot de passe sysop n’y figure que si les mots de passe sont
inclus.

## Dépannage {#trouble}

Le nœud s’arrête à la fermeture de la session
:   Paxon se termine avec la session. Pour une exploitation permanente, le [service](page:without-window#system-service) est nécessaire.

**État de PaxNet** manque dans le menu
:   PaxNet est désactivé.

Un utilisateur bloque le canal
:   Déconnectez-le sous **Connexions** et limitez-le dans la liste de blocage.
