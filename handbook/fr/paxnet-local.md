Une station sans protocole de réseau, par exemple une BBS, s’inscrit comme voisin local. PaxNet l’annonce dans le réseau et lui transmet
les connexions.

![Connexions à DB0XYZ et à la BBS DB0XYZ-8](drawing:paxnet-mailbox)

## BBS avec son propre indicatif {#own-call}

La ligne de la page **Voisins** indique le port, l’indicatif et `LOCAL` :

```
1 DB0MBX-8 LOCAL
```

Les utilisateurs atteignent la BBS à l’invite avec `C DB0MBX-8`. Les voisins FlexNet la reçoivent comme destination de coût 20. Si elle
occupe plusieurs SSID, le plus élevé figure à la fin : `1 DB0MBX-8 LOCAL 9` couvre 8 et 9.

## BBS sous un SSID du nœud {#own-ssid}

Une BBS peut aussi recevoir un SSID de la plage de PaxNet :

```
1 DB0XYZ-8 LOCAL
```

- Les connexions à DB0XYZ-8 arrivent à la BBS depuis tout le réseau ; à l’invite, `C -8` suffit.
- Si elle laisse quatre SABM sans réponse, se tait pendant 20 secondes ou refuse, PaxNet prend l’appelant à l’invite. Par AXUDP, cela prend
  environ 4 secondes. Pendant trois minutes, les appelants suivants y vont directement, sauf si la BBS se fait de nouveau entendre.
- Les voisins ne reçoivent pas de destination supplémentaire, puisque le SSID appartient déjà au nœud.
- PaxNet doit garder au moins un SSID pour lui-même.

## Caractères de FlexNet {#signs}

::: since 4.0.4062
À la place de `LOCAL`, les caractères de FlexNet suffisent à la fin de la ligne ; le SSID le plus élevé se place avant : `1 DB0MBX-8 9 $`.
PaxNet ne mesure de temps de parcours dans aucun de ces cas.

| Ligne | Effet |
|---|---|
| `1 DB0MBX-8 $` | comme `1 DB0MBX-8 LOCAL` |
| `1 DB0ABC-9 #` | de même, mais seul le sysop voit la station dans `LINKS`, `DESTINATIONS` et `FIND` |

Une station avec `#`, par exemple un terminal de service, reste accessible à tous ceux qui connaissent son indicatif. Elle est annoncée aux
voisins ; avec `1 DB0ABC-9 LOCAL )`, elle ne l’est pas.
:::

::: since 4.0.4063
Avec `@`, PaxNet vérifie en permanence si la station est là : `1 DB0MBX-8 @`. Il lui envoie un SABM toutes les trois minutes, et chaque minute
après un échec. UA ou DM suffit comme réponse ; après UA, PaxNet déconnecte aussitôt avec DISC. `LINKS` affiche le temps de parcours mesuré
en 1/10 s, par exemple `3/-` ; c’est aussi le coût de la destination.

- Si la station ne répond pas, plus aucun appelant n’attend : sous un SSID du nœud, il reçoit aussitôt l’invite, sous un indicatif propre à la
  station, un refus. Les voisins apprennent que la destination manque.
- Dès que PaxNet entend de nouveau la station, il refait le test.
- La BBS peut bloquer l’indicatif du nœud, tant qu’elle refuse la connexion avec DM.
:::

## Liaison avec la BBS {#link}

| BBS | Liaison |
|---|---|
| sur un autre ordinateur | AXUDP |
| sur le même ordinateur | AXUDP par `127.0.0.1` avec deux ports UDP différents |
| derrière un TNC | 6PACK ou KISS sur un port série |

Sur cette liaison, ne décochez pas **Ouvert aux utilisateurs** si la BBS établit elle-même des connexions à travers PaxNet, par exemple
pour le store and forward. Pour le nœud, elle est un utilisateur.

## Terminal de l’exploitant {#terminal}

Les indicatifs propres de Paxon sont joignables par le canal « PaxNet » : à l’invite, un utilisateur tape `C DL1ABC`, et la connexion
apparaît dans le terminal. Aucune inscription n’est nécessaire.

## Dépannage {#trouble}

L’invite répond à la place de la BBS
:   La BBS n’a pas accepté la connexion. Vérifiez la liaison par une connexion depuis le terminal, ainsi que le numéro de port dans la
    ligne.

La BBS ne peut pas se connecter à travers PaxNet
:   **Ouvert aux utilisateurs** n’est pas coché sur le canal, ou **Connexions par station** est trop bas.
