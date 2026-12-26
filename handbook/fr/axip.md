AXIP transmet les trames AX.25 directement dans des paquets IP (protocole 93, RFC 1226), sans UDP et sans ports. Les routeurs avec NAT ne
laissent généralement pas passer ce protocole ; [AXUDP](page:axudp) est donc préférable si la station distante le prend en charge.

## Stations distantes adaptées {#hardware}

| Logiciel de la station distante | Remarque |
|---|---|
| (X)NET | connaît aussi AXUDP |
| LinBPQ et BPQ32 | connaissent aussi AXUDP |
| JNOS | |
| `ax25ipd` sous Linux | connaît aussi AXUDP |

Ces indications reposent sur les descriptions des programmes ; tous n’ont pas été essayés avec Paxon NT.

## Prérequis {#needs}

- les adresses IPv4 des deux côtés,
- une liaison sans NAT, par exemple dans votre propre réseau ou dans HAMNET,
- le [droit](page:axip#rights) d’utiliser des sockets bruts (raw sockets).

## Configuration {#setup}

1. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `AXIP`.
2. Renseignez **Station distante** et **Nom**. Un seul périphérique est possible par station distante, car celle-ci n’est reconnue qu’à
   son adresse.
3. Cliquez sur **OK**, puis sur **Appliquer**.

## Droits {#rights}

| Système | Nécessaire |
|---|---|
| Linux | `CAP_NET_RAW` pour `paxon-core` |
| macOS | root ; pas disponible dans Paxon, utilisez AXUDP |
| Windows | démarrage avec « Exécuter en tant qu’administrateur » et une règle de pare-feu |

Linux :

```
sudo setcap cap_net_raw+ep /usr/bin/paxon-core
```

La capability vaut pour tous les utilisateurs de l’ordinateur et doit être posée de nouveau après chaque mise à jour. Redémarrez ensuite
Paxon.

Si Paxon fonctionne [dès le démarrage de l’ordinateur](page:without-window#system-service), `setcap` est sans effet. Ouvrez alors
`sudo systemctl edit paxon-core.service`, inscrivez les lignes suivantes et redémarrez avec `sudo systemctl restart paxon-core.service` :

```
[Service]
CapabilityBoundingSet=CAP_NET_RAW
AmbientCapabilities=CAP_NET_RAW
```

Sous Windows, AXIP n’est pas possible dans ce mode, car le compte `LocalService` n’a pas de droits d’administrateur.

Windows, dans une invite de commandes avec droits d’administrateur et avec l’adresse de la station distante :

```
netsh advfirewall firewall add rule name="Paxon AXIP" dir=in action=allow protocol=93 remoteip=192.0.2.20
```

## Dépannage {#trouble}

« AXIP a besoin … »
:   Le [droit](page:axip#rights) manque. Les autres périphériques ne sont pas concernés.

« Un autre périphérique AXIP a déjà la station distante … »
:   Deux périphériques ont la même station distante.

**Prêt**, mais aucune réception
:   Un routeur ou un pare-feu sur le trajet rejette le protocole 93. Passez si possible à AXUDP.
