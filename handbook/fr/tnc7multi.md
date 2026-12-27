::: since 4.0.4062
En position FlexNet, le TNC7multi d’IfD Güttner parle un protocole qui lui est propre. Paxon y gère la couche 2 et l’accès au canal et règle
le modem du TNC, sans le pilote `TncLink.dll` et sur tous les systèmes.
:::

## Matériel adapté {#hardware}

| Matériel | Remarque |
|---|---|
| TNC7multi | 1200 bauds AFSK et 9600 bauds FSK, jusqu’à 115200 bauds avec un modem supplémentaire ; USB et RS232 |

Ce type de périphérique est écrit d’après le pilote du fabricant et n’a pas encore été essayé avec le TNC ; vos retours sont les
bienvenus. Dans les positions `1k2`, `9k6` et `3` à `7`, le TNC7multi fonctionne en [KISS](page:kiss) avec la somme de contrôle SMACK, en
position `2` en [mode hôte](page:hostmode).

## Prérequis {#needs}

- commutateur du TNC en position `1`,
- câble USB ou port série,
- au-delà de 9600 bauds, un modem supplémentaire et TOS 1.16 ou plus récent.

## Configuration {#setup}

![Les propriétés d’un TNC7multi](scene:tnc7multi)

1. Mettez le commutateur du TNC sur `1`.
2. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `TNC7multi`.
3. Choisissez le [**Port série**](page:devices#serial-ports) et le **Débit (bauds)**, voir ci-dessous.
4. Choisissez le **Débit radio (bit/s)** et indiquez la **Modulation (mVcc)** dont votre transceiver a besoin.
5. Cliquez sur **OK**, puis sur **Appliquer**.

| Raccordement | Débit d’usine |
|---|---|
| USB, TOS 1.22 | 460800 |
| USB, TOS plus ancien | 115200 |
| RS232 | 38400 |

## Paramètres {#settings}

| Réglage | Signification |
|---|---|
| **Débit (bauds)** | entre l’ordinateur et le TNC ; au moins le quadruple du débit radio |
| **Débit radio (bit/s)** | 1200 en AFSK, 9600 en FSK ; les débits supérieurs exigent le modem supplémentaire |
| **Modulation (mVcc)** | tension de sortie du modem, de 100 à 2200 mV ; elle détermine l’excursion |
| **TxFIR (0-15)** | numéro du filtre d’émission ; 0 par défaut |
| **TXDELAY** | délai après le passage en émission, en unités de 10 ms, 51 au plus |
| **RxMuteD (ms)** | rend le récepteur muet après l’émission ; une valeur plus élevée aide si le transceiver produit des perturbations après la commutation |
| **Duplex intégral** | émet sans attendre que le canal soit libre |

Paxon transmet les réglages à l’ouverture du port, puis de nouveau quand le TNC ne les a plus après sa mise sous tension. La LED CON
s’allume en réception, STA en émission.

## Dépannage {#trouble}

« Le TNC ne répond pas »
:   Le commutateur n’est pas sur `1`, ou le **Débit (bauds)** n’est pas celui du raccordement.

« Erreur » avec le nom du port
:   Le port n’existe pas, un autre programme l’occupe, ou, sous Linux, le [droit d’accès](page:devices#serial-ports) manque.

Le transceiver n’émet pas alors que la LED PTT s’allume
:   Vérifiez la ligne PTT et réduisez la modulation ; certains transceivers n’émettent pas si la tension est trop élevée.
