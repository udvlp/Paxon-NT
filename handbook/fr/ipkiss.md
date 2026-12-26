IPKISS relie un TNC4e par Ethernet. Chaque port radio du TNC a sa propre adresse IP et constitue un périphérique à part dans Paxon.
L’accès au canal se fait dans le TNC, la couche 2 dans Paxon.

L’implémentation repose sur des enregistrements et n’a encore été essayée avec aucun TNC réel ; vos retours sont les bienvenus.

## Matériel adapté {#hardware}

| Matériel | Remarque |
|---|---|
| TNC4e de DL4SAI et DL1GJI | avec le programme `ipkiss`, jusqu’à trois ports radio |

Les TNC série derrière un adaptateur réseau parlent en revanche KISS sur TCP et relèvent du type de périphérique
[Direwolf](page:direwolf#hardware).

## Prérequis {#needs}

- TNC4e dans le même réseau,
- l’adresse IP de chaque port radio,
- cet ordinateur comme destination dans la configuration du TNC ; il n’envoie les trames reçues qu’à cette adresse.

## Configuration {#setup}

1. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `IPKISS`.
2. Sous **Adresse du TNC**, indiquez l’adresse du port radio.
3. Sous **Transport**, choisissez `AXUDP` ou `AXIP`, selon l’appel de `ipkiss` sur le TNC.
4. Cliquez sur **OK**, ajoutez de même les autres ports radio, puis cliquez sur **Appliquer**.

## Paramètres {#settings}

| Réglage | Signification |
|---|---|
| **Transport** | `AXUDP` avec le port UDP 93, ou `AXIP` |
| **Vérifier la somme de contrôle des trames** | à désactiver si le TNC fonctionne avec `ipkiss -c` |
| **TXDELAY**, **Persistance**, **Slottime**, **TXTAIL**, **Duplex intégral** | transmis au TNC pour chaque port radio, une fois par minute et après un reset |

## Droits {#rights}

`AXIP` exige sur chaque système le droit d’utiliser des sockets bruts, voir [AXIP](page:axip#rights). `AXUDP` n’en exige un que sous
Linux, car le port 93 est inférieur à 1024 :

```
sudo setcap cap_net_bind_service+ep /usr/bin/paxon-core
```

La capability vaut pour tous les utilisateurs de l’ordinateur et doit être posée de nouveau après chaque mise à jour. Redémarrez ensuite
Paxon. Si Paxon fonctionne [dès le démarrage de l’ordinateur](page:without-window#system-service), passez au contraire par
`systemctl edit` comme pour [AXIP](page:axip#rights), avec `CAP_NET_BIND_SERVICE`.

## Dépannage {#trouble}

**Prêt**, mais aucune réception
:   L’état se rapporte au socket ; Paxon ne reconnaît pas un TNC muet. Dès que le TNC se manifeste, l’état indique sa version et le débit
    du modem. Vérifiez sur le TNC que cet ordinateur est inscrit comme destination.

« Datagrammes rejetés pour somme de contrôle (FCS) erronée »
:   Le TNC fonctionne avec `ipkiss -c`. Désactivez **Vérifier la somme de contrôle des trames**.
