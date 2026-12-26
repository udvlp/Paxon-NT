Le soundmodem module et démodule par logiciel à travers une carte son. HDLC, accès au canal et couche 2 fonctionnent dans Paxon ; ni TNC
ni autre programme ne sont nécessaires.

| Mode | Modulation | Usage |
|---|---|---|
| 300 bit/s | AFSK, 1600/1800 Hz | ondes courtes |
| 1200 bit/s | AFSK, 1200/2200 Hz | 2 m, APRS |
| 9600 bit/s | FSK selon G3RUH | 70 cm |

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

## Niveau d’émission et excursion {#transmit-level}

En FM, le niveau d’émission détermine l’excursion. Les valeurs indicatives sont de 3 à 3,5 kHz pour l’AFSK à 1200 bit/s au pas de 25 kHz
et d’environ 3 kHz à 9600 bit/s ; au pas de 12,5 kHz, moins en proportion. Une excursion excessive entraîne un écrêtage dans le modulateur
et des distorsions chez la station distante.

Sans moyen de mesure, partez de **Niveau d’émission** 50 et réduisez le niveau jusqu’à ce que la station distante acquitte tout juste
encore sans erreur, puis remontez légèrement. En BLU sur ondes courtes, l’ALC ne doit pas entrer en action.

Compresseur, réduction de bruit et améliorations sonores doivent être désactivés dans le transceiver et dans le système d’exploitation.

## Signaux de test {#test-signals}

**Calibrer** dans la liste des périphériques émet le signal choisi pendant une minute ou jusqu’à **Arrêter** :

- 300 et 1200 bit/s : `Mark`, `Space` ou l’alternance des deux,
- 9600 bit/s : signal alterné ou test d’erreurs de bits. Une station distante avec Paxon NT compte les erreurs de bits sur la page
  **Réception**.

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
