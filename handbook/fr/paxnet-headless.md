Sans interface graphique, PaxNet fonctionne comme service dans le programme `paxon-core`. Le paquet, le service et l’accès depuis le
portable sont décrits sous [Serveur et Raspberry Pi](page:server) ; cette page traite du nœud.

## Configuration guidée {#setup}

```
sudo paxon-core --setup-paxnet
```

La commande demande, en allemand ou en anglais, l’indicatif et les SSID, les ports, les voisins, les textes, le mot de passe sysop et
l’accès pour d’autres ordinateurs. Entrée reprend la valeur proposée entre crochets. Ce n’est qu’à la fin que tout est écrit et que le
service est redémarré. Un nouvel appel modifie les paramètres existants.

Vous pouvez aussi configurer le nœud depuis le portable sous **Outils › PaxNet**.

## Fichier de paramètres {#file}

```
sudo paxon-core --edit
```

ouvre `/var/lib/paxon/paxon.toml` et vérifie le fichier avant de le reprendre. PaxNet y est un périphérique avec `type = "node"` :

```toml
[[devices]]
type = "axudp"
host = "db0abc.example.org"
name = "DB0ABC"

[[devices]]
type = "node"
call = "DB0XYZ"
ssid_high = 3
greeting = "Digipeater Example Hill"
port_numbers = ["1 AXUDP10093 DB0ABC"]
links = ["1 DB0ABC"]
```

- `port_numbers` attribue des numéros aux noms des ports. `paxon-core --check --system` affiche ces noms : inscrivez d’abord les
  périphériques, vérifiez, puis reprenez les noms.
- Les ports série s’inscrivent dans le fichier sous leur nom permanent de `/dev/serial/by-id` ; `paxon-core --list-devices` les énumère.
- Le core réécrit le fichier. Les commentaires sont alors perdus.

Toutes les clés et des exemples pour AXUDP, KISS et deux canaux radio avec BBS figurent dans le [guide joint au code
source](https://github.com/udvlp/Paxon-NT/blob/main/PAXNET.md) (en anglais). Il est aussi fourni avec le paquet.

## Droits et ports {#rights}

| Périphérique | Nécessaire |
|---|---|
| AXUDP | port UDP dans le pare-feu, par exemple `sudo ufw allow 10093/udp` ; derrière un NAT, une redirection de port |
| AXIP | `CAP_NET_RAW` |
| IPKISS | `CAP_NET_BIND_SERVICE` pour le port UDP 93, avec AXIP `CAP_NET_RAW` |

Le service reçoit des droits avec `sudo systemctl edit paxon-core.service` :

```
[Service]
CapabilityBoundingSet=CAP_NET_RAW
AmbientCapabilities=CAP_NET_RAW
```

Redémarrez-le ensuite avec `sudo systemctl restart paxon-core.service`.

## État {#status}

```
sudo paxon-core --status
```

indique les ports, les voisins, le nombre de destinations et les stations connectées. Le code de sortie est 0 si tout fonctionne ; avec
`--json`, la sortie convient à une surveillance.

## Invite dans le terminal {#node}

```
sudo paxon-core --node DL1ABC
```

vous connecte au nœud sous votre indicatif, comme [sysop](page:paxnet-sysop#commands) sans mot de passe. `QUIT` ou Ctrl+D met fin à la
connexion. Les membres du groupe `paxon` n’ont besoin de `sudo` pour aucune des deux commandes.

## Dépannage {#trouble}

`paxon-core --check --system` signale les fautes de frappe, les lignes illisibles, les ports inconnus et les droits manquants
:   Le code de sortie est 0 s’il n’y a rien à signaler.

Le nœud ne démarre pas
:   `journalctl -u paxon-core -n 50` en montre la cause, le plus souvent un port dont le périphérique manque, ou une erreur dans le
    fichier.
