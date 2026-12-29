::: since 4.0.4068
Un modem PACTOR de SCS amène Paxon sur ondes courtes : PACTOR et packet sont deux canaux radio d’un même périphérique. Paxon reconnaît
lui-même le type du modem et le joint par le port série, l’USB ou le réseau.
:::

## Matériel adapté {#hardware}

| Matériel | Canaux radio |
|---|---|
| DR-9400 | `DR-9400 Packet` et `DR-9400 PACTOR` ; aussi par le réseau |
| DR-7000, DR-7400, DR-7800 | un port packet et un port PACTOR |
| PTC-II, PTC-IIpro, PTC-IIe, PTC-IIex, PTC-IIusb | PACTOR et les ports packet des modems intégrés |

Ces indications reposent sur la documentation du fabricant ; les modems DR n’ont pas encore été essayés avec Paxon NT. Le Tracker et le DSP
TNC n’ont pas le PACTOR ; utilisez-les en [KISS](page:kiss) ou en [mode hôte](page:hostmode).

## Prérequis {#needs}

- un modem avec mode hôte WA8DED dans le firmware, ce qui est le cas d’usine chez SCS,
- un port série, l’USB ou, pour le DR-9400, une liaison réseau,
- le débit réglé dans le modem.

## Configuration {#setup}

![Les propriétés d’un modem PACTOR](scene:pactor)

1. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `SCS PACTOR/PR`.
2. Sous **Port**, choisissez le [port série](page:devices#serial-ports) ou indiquez l’adresse du DR-9400 avec le port 3000, par exemple
   `pxdragon-lan:3000`, par Wi-Fi `pxdragon-wlan:3000`.
3. Pour une liaison série, choisissez le **Débit (bauds)** ; la valeur par défaut est de 38400 bauds.
4. Cliquez sur **OK**, puis sur **Appliquer**.

Quand le modem est **Prêt**, la fenêtre nomme ses canaux radio avec le type reconnu. Un modem déjà configuré comme `Hostmode` continue de
fonctionner sans changement ; même après le passage à `SCS PACTOR/PR`, les identifiants de ses canaux radio restent les mêmes.

## Paramètres {#settings}

| Réglage | Signification |
|---|---|
| **Modulation (packet)** | `R300` et `R600` sont le Robust Packet sur ondes courtes, `1200` l’AFSK, `9600` la FSK ; **inchangé** conserve le réglage du modem |
| **TXDELAY (packet, ms)** | délai après le passage en émission, jusqu’à 30000 ms ; 0 conserve le réglage du modem |
| **Suivre les connexions PACTOR d’autres stations** | mode Listen sur le canal PACTOR |
| **Initialisation**, **Désinitialisation** | autres commandes du mode hôte, voir [TNC en mode hôte](page:hostmode#init) |

Paxon ne règle la modulation et le TXDELAY que sur les modems DR. Pour le PTC-II, les commandes correspondantes vont dans l’**Initialisation**.
Là aussi, le DR-9400 attend les temps en millisecondes.

## Connexion {#connect}

Dans la fenêtre **Connecter**, choisissez le canal radio pour PACTOR ou pour packet. Pendant une connexion PACTOR, deux commandes règlent le sens
de l’émission :

| Commande | Touche | Effet |
|---|---|---|
| **Connexion › Pactor › ChangeOver** | `Ctrl+Y` | cède l’émission dès que tout est envoyé |
| **Connexion › Pactor › BreakIn** | `Ctrl+B` | reprend l’émission à la station distante |

## Dépannage {#trouble}

« Le TNC ne répond pas »
:   Vérifiez l’alimentation, le câble et le **Débit (bauds)**, sur le réseau l’adresse et le port. Aucun autre programme ne doit occuper le modem.

Un autre programme ne reconnaît plus le modem DR
:   À l’ouverture, Paxon désactive la compatibilité PTC-II (`PTCC 0`) pour que le modem indique son type ; des programmes comme AirMail en ont
    besoin. Ce n’est pas enregistré : éteignez puis rallumez le modem, ou entrez `PTCC 1` en mode terminal.

Aucune connexion ne s’établit en PACTOR
:   Vérifiez la fréquence, la bande latérale et le niveau audio sur le transceiver ; Paxon ne les règle pas.
