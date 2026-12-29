SRP (Serial Ring Protocol de DL1GJI, appelé SRPM dans (X)NET) exploite en anneau, sur un seul port série, plusieurs TNC totalisant jusqu’à
16 ports radio. L’accès au canal se fait dans les TNC, la couche 2 dans Paxon. Pour un seul TNC,
[6PACK](page:sixpack) ou [KISS](page:kiss) est le choix le plus simple.

## Matériel adapté {#hardware}

| Matériel | Remarque |
|---|---|
| TNC2, par exemple TNC2C et TNC2H | avec TRKISS en EPROM ; 19200 bauds au plus sans modification |
| TNC3, par exemple TNC3S | avec TRKISS ; un port radio par modem |
| SCS PTC-IIpro et DR-7800 | commutation avec un modèle, voir ci-dessous |

## Prérequis {#needs}

- le même débit pour tous les TNC,
- un câblage en anneau : TXD de l’ordinateur vers le RXD du premier TNC, le TXD de celui-ci vers le suivant, le dernier de retour vers
  l’ordinateur,
- un port série ou un adaptateur USB.

## Configuration {#setup}

1. Câblez les TNC en anneau selon leur manuel.
2. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `SRP`.
3. Choisissez **Port série** et **Débit** ; la valeur par défaut est de 19200 bauds.
4. Indiquez le **Port de l’anneau**. Les ports radio sont numérotés dans l’ordre de l’anneau, à partir de 0.
5. Pour chaque autre port radio, y compris le second port d’un TNC3, ajoutez un périphérique sur le même port série, puis cliquez sur
   **Appliquer**. Le débit et le contrôle RTS/CTS sont les mêmes pour tous les périphériques d’un port série.

Les TNC de SCS doivent d’abord être commutés : sur la page **Mode KISS**, choisissez le **Modèle** et cliquez sur **Insérer**, pour un
seul des périphériques de l’anneau. Paxon envoie les lignes tant que l’anneau ne répond pas ; le périphérique fermé en dernier quitte le
mode. Avec les TNC équipés de TRKISS, cette étape est inutile.

Dès que les TNC les communiquent, l’état indique la version et le débit du modem.

## Paramètres {#settings}

| Réglage | Signification |
|---|---|
| **Port de l’anneau** | port radio dans l’anneau, à partir de 0 |
| **TXDELAY**, **Persistance**, **Slottime**, **TXTAIL** | transmis au TNC pour chaque port radio |

## Dépannage {#trouble}

« Pas de port … dans l’anneau »
:   Le nombre entre parenthèses indique les ports radio présents. La numérotation commence à 0.

« Le TNC ne répond pas »
:   L’anneau est interrompu : vérifiez l’alimentation et le câblage de tous les TNC, ainsi que leurs débits.

« … : utilisé par un autre périphérique avec d’autres paramètres »
:   Des périphériques sur le même port série ont des débits ou un contrôle RTS/CTS différents.
