Dans Paxon, un *périphérique* est un accès à un canal radio ou à une station distante du réseau : carte son, TNC, modem radio, autre
programme ou liaison IP. Chaque type de périphérique a sa propre page avec les prérequis, le matériel adapté et les paramètres.

## Configurations courantes {#easy}

*Transceiver sans TNC*
:   [Soundmodem](page:soundmodem). Avec un transceiver à carte son USB, le câble USB suffit, sinon il faut une interface avec commande du
    PTT.

*TNC existant*
:   [6PACK](page:sixpack), s’il existe un firmware pour cela, sinon [KISS](page:kiss). La couche 2 fonctionne alors dans Paxon.

*Aucun digipeater à portée radio*
:   [AXUDP](page:axudp) par Internet ou HAMNET. L’exploitant du digipeater doit inscrire la liaison de son côté.

## Matériel et type de périphérique {#have}

Le type de périphérique se choisit sous **Outils › Paramètres › Périphériques** avec **Ajouter**.

::: since 4.0.4070
Pour chaque type de périphérique, la boîte de dialogue indique à quel matériel ou à quels programmes il est destiné et ce qu’il exige.
:::

| Matériel ou station distante | Type de périphérique |
|---|---|
| Transceiver à carte son USB ou interface à carte son | `Soundmodem`, voir [Soundmodem](page:soundmodem) |
| TNC avec 6PACK, seul ou en anneau | `6PACK`, voir [6PACK](page:sixpack) |
| TNC2, TNC3, NinoTNC, Mobilinkd et autres TNC avec KISS | `KISS série`, voir [TNC KISS](page:kiss) |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710, TS-2000 | `KISS série`, voir [Kenwood](page:kiss#kenwood) |
| Digipeater par Internet ou HAMNET | `AXUDP`, voir [AXUDP](page:axudp) |
| Utilisateurs de n’importe quelle adresse, sur votre propre digipeater | `AXUDP accès utilisateurs`, voir [AXUDP accès utilisateurs](page:axudp-users) |
| TNC2 ou TNC3 en mode hôte WA8DED | `Hostmode`, voir [TNC en mode hôte](page:hostmode) |
| Modem PACTOR de SCS : DR-9400, DR-7x00, PTC-II | `SCS PACTOR/PR`, voir [PACTOR avec les modems SCS](page:pactor) |
| Modem USB AS296 ou AS607 d’AATiS | `AATiS`, voir [Modems AATiS](page:aatis) |
| PR430, Quansheng UV-K5 V3 avec modem Paxon | `PR430`, voir [PR430 et UV-K5 V3](page:pr430) |
| TNC7multi en position FlexNet | `TNC7multi`, voir [TNC7multi](page:tnc7multi) |
| Dire Wolf et autres programmes avec KISS sur TCP | `KISS sur TCP`, voir [KISS sur TCP](page:direwolf) |
| Programmes avec interface AGWPE | `AGWPE`, voir [AGWPE](page:agwpe) |
| FlexNet32 sous Windows | `PC/FlexNet`, voir [PC/FlexNet](page:flexnet) |
| Station distante qui ne connaît qu’AXIP | `AXIP`, voir [AXIP](page:axip) |
| Anneau de TNC avec TRKISS | `SRP`, voir [Anneau SRP](page:srp) |
| TNC4e sur le réseau | `IPKISS`, voir [IPKISS](page:ipkiss) |

Si un TNC connaît plusieurs modes, préférez 6PACK à KISS et KISS au mode hôte. Avec 6PACK, le TNC signale la DCD et l’état d’émission en
temps réel. Seuls 6PACK et KISS donnent accès à tous les paramètres AX.25, à AX.25 2.2 et à l’affichage complet dans le moniteur et
l’inspecteur de liaison.

## Plusieurs périphériques {#several}

Jusqu’à 32 périphériques fonctionnent en même temps. Le canal radio se choisit à la connexion. La page [Gérer les
périphériques](page:devices#several) indique ce que plusieurs périphériques peuvent partager.
