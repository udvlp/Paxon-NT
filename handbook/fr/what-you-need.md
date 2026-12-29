Le packet radio transmet des données selon le protocole AX.25. Dans une connexion, la couche 2 sécurise la liaison : la station distante
acquitte chaque trame I, les trames manquantes sont répétées. Sans connexion, on émet des trames UI, par exemple pour les balises et
l’APRS ; elles ne sont pas acquittées.

![De l’ordinateur au digipeater et à la BBS, par le transceiver](drawing:station)

## Indicatif {#licence}

Chaque trame porte l’indicatif de l’expéditeur. Un indicatif valable est nécessaire aussi par [AXUDP](page:axudp), car la station distante
peut retransmettre la connexion sur un canal radio.

La réception seule est possible sans indicatif enregistré ; le [moniteur](page:monitor) affiche toutes les trames du canal.

## Ordinateur {#computer}

Paxon fonctionne sous Linux, sous macOS à partir de la version 11 et sous Windows à partir de Windows 7 SP1, y compris sur un Raspberry
Pi. Aucune puissance de calcul particulière n’est requise, même pour le soundmodem. Sous Linux, la fenêtre a besoin de X11 ou de Wayland.

## Accès au canal radio {#device}

*Carte son*
:   Paxon module et démodule lui-même : AFSK à 300 et 1200 bit/s, FSK selon G3RUH à 9600 bit/s. Il faut une liaison BF avec PTT, par une
    interface ou par la carte son USB du transceiver.

*TNC*
:   Le modem et le HDLC se trouvent dans le TNC. Sont pris en charge entre autres 6PACK, KISS et le mode hôte.

*IP*
:   AXUDP transporte les trames AX.25 par Internet ou HAMNET jusqu’à un digipeater, sans transceiver propre.

La page [Choix du périphérique](page:choose-device) indique quel type de périphérique correspond à quel matériel.

## Station distante {#other-station}

Pour la première connexion, il vous faut un digipeater ou une BBS à portée, avec sa fréquence, son décalage et son débit. Sur 2 m, l’AFSK
à 1200 bit/s est courant, sur 70 cm aussi la FSK à 9600 bit/s.
