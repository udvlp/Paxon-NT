Outre les trames, 6PACK transmet en temps réel la DCD et l’état d’émission du TNC. C’est donc Paxon qui commande l’accès au canal, et
jusqu’à sept TNC peuvent fonctionner en anneau sur un seul port série. Paxon se comporte comme le pilote FlexNet `6pack.dll`.

## Matériel adapté {#hardware}

| Matériel | Remarque |
|---|---|
| TNC2, par exemple TNC2C et TNC2H | avec l’EPROM `6pack.bin` du groupe FlexNet |
| TNC3S | avec firmware 6PACK ; les deux modems sont deux périphériques dans Paxon. Éprouvé sous cette forme. |
| Quansheng UV-K5 V3 | avec firmware 6PACK ; avec [`PR430`](page:pr430#uv-k5), Paxon commande en plus la fréquence |

Le PR430 a son [propre type de périphérique](page:pr430).

## Prérequis {#needs}

- un ou plusieurs TNC avec firmware 6PACK,
- un port série ou un adaptateur USB,
- le même débit pour tous les TNC.

Un TNC seul se raccorde comme d’habitude. Dans l’*anneau*, le TXD de l’ordinateur va au RXD du premier TNC, le TXD de celui-ci au suivant,
et celui du dernier revient à l’ordinateur ; les détails figurent dans le manuel des TNC.

## Configuration {#setup}

1. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `6PACK`.
2. Choisissez **Port série** et **Débit**.
3. Indiquez le **Numéro du TNC** : 0 pour le premier ou l’unique TNC.
4. Cliquez sur **OK**.
5. Pour chaque autre TNC, ajoutez un périphérique avec le même port série, le même débit et le numéro suivant.
6. Cliquez sur **Appliquer**.

## Paramètres {#settings}

| Réglage | Signification |
|---|---|
| **Numéro du TNC** | position dans l’anneau, 0 à 6 |
| **TXDELAY** | délai après le passage en émission, en unités de 10 ms ; 15 correspond à 150 ms |
| **Persistance**, **Slottime** | accès au canal selon la p-persistance, d’ordinaire 63 et 10 (100 ms) |
| **Duplex intégral** | émet sans tenir compte de la DCD ; seulement si les fréquences d’émission et de réception sont distinctes |

## Calibrer {#calibrate}

**Calibrer** sous **Outils › Paramètres › Périphériques** fait émettre au TNC un signal de test pour régler l’excursion : quatre émissions
d’environ 15 secondes chacune en une minute, interrompues avant terme par **Arrêter**.

::: tip
Utilisez pour cela une charge fictive ou une fréquence libre.
:::

## Vérification {#check}

Contrairement à KISS, les TNC se manifestent lors de l’initialisation. L’état **Prêt** confirme donc aussi que le TNC répond.

## Dépannage {#trouble}

« Le TNC ne répond pas »
:   Vérifiez l’alimentation, le câblage, le débit et le firmware. Dans l’anneau, un seul TNC en panne interrompt la communication avec
    tous.

« … : utilisé par un autre périphérique avec d’autres paramètres »
:   Des périphériques sur le même port série ont des débits ou un contrôle RTS/CTS différents.

La réception fonctionne, l’émetteur ne passe pas en émission
:   Le TNC signale la DCD en permanence. Avec les modems à détection de porteuse simple, le squelch doit être fermé.
