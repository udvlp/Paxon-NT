Le soundmodem module et démodule par logiciel à travers une carte son. HDLC, accès au canal et couche 2 fonctionnent dans Paxon ; ni TNC
ni autre programme ne sont nécessaires.

| Mode | Modulation | Usage |
|---|---|---|
| 1200 bit/s | AFSK, 1200/2200 Hz | 2 m, APRS |
| 9600 bit/s | FSK selon G3RUH | 70 cm |

::: since 4.0.4070
Sur ondes courtes s’y ajoute [Robust Packet](page:soundmodem#robust-packet) à 200 ou 600 bit/s. Il remplace l’AFSK à 300 bit/s : un
soundmodem ainsi réglé continue en R300.
:::

## Prérequis {#needs}

- *Transceiver à carte son USB* : câble USB.
- *Autres transceivers* : interface à carte son USB avec commande du PTT, par exemple Digirig ou SignaLink USB, et câble adapté.

À 1200 bit/s, les prises haut-parleur et microphone suffisent. 9600 bit/s exigent une prise de données avec accès direct au discriminateur
et au modulateur, sans désaccentuation ni préaccentuation, et une carte son échantillonnant à 38400 Hz au moins.

![BF dans les deux sens et ligne PTT](drawing:sound-card)

## Matériel adapté {#hardware}

| Matériel | **PTT** |
|---|---|
| Icom IC-705, IC-7300, IC-9700 | `CI-V` par le câble USB |
| Yaesu FT-991A, Kenwood TS-590SG et autres avec carte son USB | `RTS` ou `DTR`, selon le réglage du menu du transceiver |
| SignaLink USB | **aucun** (VOX dans l’interface) |
| Digirig Mobile | `RTS` |
| AIOC pour portatifs Baofeng, Quansheng et similaires | `CM108` |
| Série DRA et RA-35 de Masters Communications | `CM108` |

Ces indications reposent sur la documentation des fabricants ; tous les appareils n’ont pas été essayés avec Paxon NT.

## Configuration {#setup}

1. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `Soundmodem`.
2. Pour **Entrée (enregistrement)** et **Sortie (lecture)**, choisissez la carte son de l’interface, et non le périphérique par défaut du
   système ; sinon, les sons du système sont émis eux aussi.
3. Choisissez le **Mode**.
4. Sous **PTT**, choisissez la commande de l’émetteur.
5. Cliquez sur **OK**, puis sur **Appliquer**.

![Les propriétés du soundmodem](scene:soundmodem)

## PTT {#ptt}

| **PTT** | Commande de l’émission |
|---|---|
| **aucun** | VOX dans l’interface ou le transceiver |
| `RTS`, `DTR` | ligne de contrôle d’un port série, choisi sous **Port PTT** |
| `CM108` | broche GPIO d’une puce son USB de la famille CM108 ; **GPIO** 3 est d’usage |
| `CI-V` | commande CAT aux transceivers Icom ; adresse et débit comme réglés dans le transceiver |

CI-V a été essayé avec l’IC-9700.

## Niveau de réception {#receive-level}

La page **Réception** des propriétés affiche le niveau et les statistiques du démodulateur en marche :

![La réception est bien réglée](scene:soundmodem-reception)

**Niveau d’enregistrement** évalue le niveau (« trop faible », « bon », « saturé ») ; en dessous figurent l’état du canal, libre ou occupé,
et le nombre de trames reçues, corrigées par FEC et endommagées. La liste des périphériques en donne un résumé.

1. Ouvrez entièrement le squelch. Paxon tire la DCD du démodulateur, pas du squelch.
2. Réglez le niveau d’enregistrement pour que **Dernière trame** indique -20 à -6 dB et **Niveau d’enregistrement** « bon ».

Si **Trames endommagées** augmente fortement par rapport à **Trames reçues**, l’entrée est saturée, le niveau trop bas ou le signal trop
faible.

## Cascade {#waterfall}

::: since 4.0.4070
**Affichage › Cascade** montre le spectre de l’enregistrement au fil du temps, dix lignes par seconde, la plus récente en haut :

![Paquets de trois stations, celle du milieu est 90 Hz trop haut](scene:waterfall)

Les lignes pointillées marquent la place du signal : avec Robust Packet les deux porteuses extérieures (1290 et 1710 Hz), en AFSK les deux
tonalités. Réglez le transceiver pour que les paquets de la station distante se trouvent entre elles. À 9600 bit/s, il n’y a pas de lignes.

Les couleurs s’adaptent au bruit. Si la partie supérieure du spectre reste constamment sombre, c’est le filtre du transceiver qui limite.
:::

::: since 4.0.4071
Vos propres émissions, signaux de test compris, apparaissent sur un fond uniformément sombre comme une station forte, quel que soit le
niveau d’émission : Paxon montre ce qu’il remet à la carte son, pas le signal de l’émetteur. En **Duplex intégral**, l’enregistrement
continue à la place.
:::

## Robust Packet {#robust-packet}

::: since 4.0.4070
Robust Packet (RPR) de SCS transmet l’AX.25 sur ondes courtes en paquets dotés de leur propre correction d’erreurs : huit porteuses à 50 Bd
chacune entre 1290 et 1710 Hz, code convolutif et entrelaceur sur tout le paquet. Paxon décode les paquets faibles de façon itérative
(turbo) et suit la phase de chaque porteuse sur tous les symboles. Dans le bruit, un rapport signal/bruit d’environ −8,5 dB (dans 3 kHz)
suffit ainsi en R300, et de −3 dB en R600. La couche 2 reste AX.25.

| **Mode** | Débit net | Balises, APRS et autres trames UI |
|---|---|---|
| `Robust Packet R300` | 200 bit/s | partent en R300 |
| `Robust Packet R600` | 600 bit/s | partent en R600 |

- Les deux vitesses sont toujours reçues.
- Les connexions commencent en R300. Ensuite, chaque station recommande à l’autre dans chaque paquet la vitesse que permet sa réception ; si
  une réponse manque, la suite se fait en R300. Dans le bruit, Paxon recommande R600 à partir d’un rapport signal/bruit d’environ −1 dB.
- Les trames d’une connexion se partagent un paquet : jusqu’à huit, au plus 300 octets en R300 et 560 en R600.
- **Correction d’erreurs** et **Accentuation 2200 Hz** ne s’appliquent pas ici.
- Les deux stations emploient la même bande latérale, d’ordinaire l’USB. Le milieu du signal se trouve 1500 Hz au-dessus de la fréquence
  porteuse affichée ; le récepteur compense un décalage jusqu’à 180 Hz. La [cascade](page:soundmodem#waterfall) aide à s’accorder.
- La puissance moyenne est inférieure de 3,5 dB à la puissance de crête (PEP) : 100 W PEP font 45 W en moyenne. Choisissez un niveau auquel
  l’ALC n’intervient pas.

Un paquet dure jusqu’à 13 secondes en R300. Réduisez **Maxframe (1-7)** à 2 ou 3 sur la page [**AX.25**](page:ax25#page).

Le procédé a été essayé sur ondes courtes avec WinRPR à l’autre bout, mais pas encore avec des modems de SCS.
:::

## Niveau d’émission et excursion {#transmit-level}

En FM, le niveau d’émission détermine l’excursion. Les valeurs indicatives sont de 3 à 3,5 kHz pour l’AFSK à 1200 bit/s au pas de 25 kHz
et d’environ 3 kHz à 9600 bit/s ; au pas de 12,5 kHz, moins en proportion. Une excursion excessive entraîne un écrêtage dans le modulateur
et des distorsions chez la station distante.

Sans moyen de mesure, partez de **Niveau d’émission** 50 et réduisez le niveau jusqu’à ce que la station distante acquitte tout juste
encore sans erreur, puis remontez légèrement. En BLU sur ondes courtes, l’ALC ne doit pas entrer en action.

Compresseur, réduction de bruit et améliorations sonores doivent être désactivés dans le transceiver et dans le système d’exploitation.

::: since 4.0.4074
Un **Niveau d’émission** modifié prend effet dès **Appliquer**, même sur un signal de test en cours et sans couper les connexions en cours.
:::

## Niveau des deux tonalités {#emphasis}

À 1200 bit/s par la prise microphone, le filtre de certains transceivers affaiblit la tonalité de 2200 Hz plus que celle de 1200 Hz.
Paxon le compense de lui-même à la réception ; les modems anciens, comme ceux à TCM3105, décodent mal de tels signaux.
**Accentuation 2200 Hz** y remédie à l’émission, de -12 à 12 dB ; une valeur négative affaiblit 2200 Hz. La plus forte des deux tonalités
garde le **Niveau d’émission**, l’autre est affaiblie.

1. Avec **Calibrer**, émettez successivement `Mark` (1200 Hz) et `Space` (2200 Hz) et comparez l’excursion.
2. Réglez **Accentuation 2200 Hz** pour qu’elle soit à peu près la même pour les deux.
3. Réglez ensuite à nouveau le **Niveau d’émission**.

## Signaux de test {#test-signals}

**Calibrer** dans la liste des périphériques émet le signal choisi pendant une minute ou jusqu’à **Arrêter** :

- 1200 bit/s : `Mark`, `Space` ou l’alternance des deux,
- 9600 bit/s : signal alterné ou test d’erreurs de bits. Une station distante avec Paxon NT compte les erreurs de bits sur la page
  **Réception**.

::: since 4.0.4070
Avec Robust Packet, le signal alterné émet les huit porteuses avec la même modulation que les paquets, pour régler l’ALC.
:::

## Autres paramètres {#settings}

| Réglage | Signification |
|---|---|
| **Correction d’erreurs** | FEC des trames émises. **aucune** : AX.25 pur. `FX.25` : octets de contrôle Reed-Solomon, ignorés par les récepteurs anciens. `IL2P` : décodable seulement par les stations IL2P, avec ou sans CRC. Les trois sont toujours reçus. |
| **Canal** | canal gauche ou droit de la carte son |
| **TXDELAY** | délai entre le passage en émission et la première trame, en unités de 10 ms ; 30 correspond à 300 ms |
| **Persistance**, **Slottime** | accès au canal selon la p-persistance ; Slottime en unités de 10 ms |

## Plusieurs soundmodems sur une carte son {#shared}

*Deux transceivers*
:   L’un sur le **Canal** gauche, l’autre sur le droit, chacun avec son propre PTT, par exemple `RTS` et `DTR` du même port série.

*1200 et 9600 bit/s sur un transceiver*
:   Choisissez pour les deux les mêmes périphériques audio, les mêmes canaux et le même PTT. Ils s’attendent alors l’un l’autre ; pendant
    que l’un émet, l’autre n’émet ni ne reçoit.

## Dépannage {#trouble}

« Périphérique audio … introuvable »
:   L’interface manque ou porte un autre nom après avoir été rebranchée. Sélectionnez-la à nouveau.

Aucun niveau de réception
:   Mauvaise entrée, ou le système d’exploitation refuse l’accès au microphone. L’autorisation se trouve sous « Confidentialité et
    sécurité », dans macOS comme dans Windows.

L’émetteur ne passe pas en émission
:   Vérifiez le type de **PTT** et le port. Sous Linux, `CM108` exige le droit d’écriture sur `/dev/hidraw*`, un port série le groupe
    [`dialout`](page:devices#serial-ports).

L’émetteur passe en émission, la station distante ne répond pas
:   Le plus souvent, l’excursion est trop forte ou le TXDELAY trop court. Réduisez le **Niveau d’émission** et augmentez le **TXDELAY**.
