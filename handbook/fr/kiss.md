En mode KISS, le TNC se charge du modem, du HDLC et de l’accès au canal, la couche 2 fonctionne dans Paxon. Presque tous les TNC
connaissent KISS, y compris ceux qui sont intégrés à certains transceivers.

::: since 4.0.4070
Ce type de périphérique s’appelle `KISS série` ; jusqu’à la version 4.0.4069, c’était `KISS`.
:::

S’il existe un firmware 6PACK pour le TNC, préférez [6PACK](page:sixpack) : le TNC signale alors la DCD et l’état d’émission en temps
réel, et Paxon voit s’il répond.

## Matériel adapté {#hardware}

| Matériel | Remarque |
|---|---|
| TNC2 et copies, par exemple TNC2C, TNC2H, PacComm Tiny-2, MFJ-1270 | passage en KISS avec un [modèle](page:kiss#kiss-mode) |
| Kantronics KPC-3, KPC-3 Plus, KPC-9612 | passage en KISS avec `INTFACE KISS` et `RESET` |
| TNC3S et TNC31S | avec un logiciel KISS ; pour deux modems, un périphérique chacun avec son propre **Port KISS** |
| SCS PTC-II, Tracker et DR-7800 | passage en KISS avec `@K` |
| NinoTNC N9600A | toujours en mode KISS, 57600 bauds par USB |
| Mobilinkd TNC3 et TNC4 | toujours en mode KISS, par USB |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710, TS-2000 | TNC intégré, voir [Kenwood](page:kiss#kenwood) |

Ces indications reposent sur la documentation des fabricants ; tous les appareils n’ont pas été essayés avec Paxon NT.

## Prérequis {#needs}

- un TNC avec mode KISS, relié au transceiver,
- un port série ou un adaptateur USB,
- le débit du port terminal du TNC.

## Configuration {#setup}

1. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `KISS série`.
2. Choisissez [**Port série**](page:devices#serial-ports) et **Débit**.
3. Si le TNC ne démarre pas en mode KISS, indiquez sur la page **Mode KISS** les commandes qui l’y font passer, voir ci-dessous.
4. Cliquez sur **OK**, puis sur **Appliquer**.

## Passage en mode KISS {#kiss-mode}

À l’ouverture du périphérique, Paxon peut envoyer des commandes à l’interpréteur de commandes du TNC, et de nouveau si le TNC y retombe :

![La page « Mode KISS » avec le modèle pour un TNC2](scene:kiss-mode)

1. Choisissez un **Modèle**, par exemple « TNC2 (TAPR) » ou « TNC2 (TheFirmware) ».
2. **Insérer** reprend ses commandes sous **Lignes avant l’exploitation**. Elles peuvent être modifiées et complétées, une commande par
   ligne.
3. **Quitter KISS à la fermeture** remet à la fin le TNC dans le mode précédent.

## Transceivers Kenwood {#kenwood}

Les TH-D72, TH-D74, TH-D75 et TM-D710 ont un TNC intégré, qui apparaît comme port série.

1. Ajoutez un périphérique `KISS série` avec ce port.
2. Sur la page **Mode KISS**, choisissez le modèle du transceiver.
3. Réglez **Bande de données** et **Débit radio (bit/s)** (1200 ou 9600) et cliquez sur **Insérer**.
4. Cliquez sur **OK**, puis sur **Appliquer**.

La fréquence se règle sur le transceiver, sur la bande de données. Les modèles ont été établis d’après les manuels de Kenwood et n’ont pas
encore été essayés sur les appareils ; vos retours sont les bienvenus.

::: since 4.0.4074
Il existe aussi un modèle pour le TNC intégré du TS-2000. La bande de données et le TNC lui-même se règlent sur le transceiver :

| Menu | Réglage |
|---|---|
| 46 | bande de données : MAIN ou SUB |
| 47 | débit radio : 1200 ou 9600, comme dans le modèle |
| 55 | ON met le TNC en marche, l’afficheur indique « PKT » |
| 56 | débit de la prise COM, comme **Débit (bauds)** dans Paxon |

Tant que le menu 55 est sur ON, aucun autre programme ne peut commander le transceiver par la prise COM.
:::

## Paramètres {#settings}

| Réglage | Signification |
|---|---|
| **Port KISS** | port radio des TNC à plusieurs modems, sinon 0 ; un périphérique par port |
| **Somme de contrôle KISS** | protège la liaison série : une trame qui y est endommagée est rejetée, puis répétée par la couche 2 ; le TNC doit connaître la même méthode (SMACK, ou RMNC comme avec FlexNet) |
| **TXDELAY** | délai après le passage en émission, en unités de 10 ms ; 25 correspond à 250 ms |
| **Envoyer les paramètres** | transmet TXDELAY, persistance et slottime au TNC ; sans coche, ses propres valeurs s’appliquent |
| **Contrôle RTS/CTS** | contrôle de flux matériel, seulement si le TNC le prend en charge |

::: since 4.0.4065
**Le TNC signale la fin d’émission (ACKMODE)** fait confirmer chaque trame par le TNC dès qu’elle est émise. T1 ne démarre alors qu’à ce
moment, même si le TNC attend longtemps que le canal soit libre ; sans ACKMODE, Paxon l’estime d’après la longueur et le débit radio. Le
TNC doit prendre en charge ACKMODE, comme le NinoTNC. Si les confirmations n’arrivent pas, Paxon émet de nouveau sans ACKMODE. Il n’est
pas possible avec une somme de contrôle KISS. La fonction n’a pas encore été essayée avec un TNC.
:::

## Dépannage {#trouble}

« Erreur » avec le nom du port
:   Le port n’existe pas, un autre programme l’occupe, ou, sous Linux, le [droit d’accès](page:devices#serial-ports) manque.

**Prêt**, mais aucune réception
:   KISS ne donne aucun retour d’information, Paxon ne peut donc pas reconnaître un TNC muet. Vérifiez le débit et le mode KISS. Si le
    témoin DCD du TNC ne réagit pas, cherchez du côté du squelch, du niveau BF ou du câble.

L’émetteur ne passe pas en émission
:   Vérifiez la ligne PTT. Si la DCD reste active en permanence, le TNC n’émet pas.
