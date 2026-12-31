Un TNC ou une carte son ne peut être ouvert que par un programme à la fois. Paxon met donc ses canaux radio à la disposition d’autres
programmes, par un serveur KISS et un serveur AGWPE, par exemple pour une carte APRS.

::: since 4.0.4071
Scripts et agents IA ont une interface à eux, voir [Scripts et agents IA](page:scripts).
:::

## Activation {#switch-on}

1. Cliquez à droite dans la barre de menus sur le nom de l’ordinateur et choisissez **Accessible depuis d’autres ordinateurs**.
2. Sur la page **Serveur KISS**, activez l’option **Activer le serveur KISS**.
3. Cliquez sur **Appliquer**. L’adresse du serveur s’affiche en dessous.
4. Dans l’autre programme, choisissez *KISS sur TCP* (aussi appelé *TCPKISS* ou *Network KISS*) avec l’adresse `127.0.0.1` et le port
   `8001`.

![La page « Serveur KISS » avec un programme connecté](scene:kiss-server)

La page énumère les programmes connectés. Les trames qu’ils émettent figurent dans le [moniteur](page:monitor).

## KISS ou AGWPE {#which}

| Page | Usage |
|---|---|
| **Serveur KISS** | programmes qui s’adressent à un TNC KISS par TCP ; la couche 2 se trouve dans le programme |
| **Serveur AGWPE** | programmes pour AGW Packet Engine ; en plus, connexions par la couche 2 de Paxon et données du moniteur |

Les deux serveurs peuvent fonctionner en même temps. Les ports usuels sont 8001 pour KISS et 8000 pour AGWPE. Pour l’APRS, les deux
conviennent.

::: since 4.0.4065
Si un programme émet par KISS avec ACKMODE, Paxon confirme chaque trame dès qu’elle est émise.
:::

## Connexions {#connections}

Par le serveur AGWPE, un programme peut établir des connexions et en accepter sous l’indicatif qu’il a déclaré. Attribuez-lui un SSID que
Paxon n’utilise pas : les connexions aux indicatifs propres de Paxon vont toujours à Paxon. Si deux programmes déclarent le même
indicatif, c’est le premier qui l’obtient.

Ces connexions n’occupent aucun canal dans Paxon. La page **Serveur AGWPE** les indique pour chaque programme. Quand le programme
s’arrête, Paxon coupe ses connexions.

Les programmes qui ont leur propre couche 2 peuvent aussi établir des connexions par KISS, mais pas par les TNC en mode hôte ni FlexNet.

## Paramètres {#settings}

| Réglage | Signification |
|---|---|
| **Seulement les programmes de cet ordinateur** | accès local uniquement |
| **Aussi les programmes du réseau local** | accès depuis d’autres ordinateurs par l’adresse de cet ordinateur |
| **Seulement ces adresses** | limitation à des adresses ou à des réseaux, séparés par des virgules, par exemple `192.168.1.0/24` ; vide : tous |
| **Canal** | un canal radio ou **Tous les canaux** ; dans ce cas, le programme choisit par le numéro de port, la liste en dessous montre la correspondance |
| **Les programmes reçoivent aussi ce qu’émettent Paxon et les autres** | sans coche, ils ne reçoivent que les trames reçues |

::: warning
KISS et AGWPE ne connaissent pas d’authentification efficace. Quiconque atteint le port peut émettre avec vos transceivers. Ne l’ouvrez
que dans des réseaux sûrs, si possible pour certaines adresses seulement, et ne le redirigez pas depuis Internet.
:::

## Dépannage {#trouble}

« Ne fonctionne pas encore »
:   Le port est occupé, souvent par Dire Wolf sur 8001. Choisissez-en un autre, dans le programme aussi.

« Un périphérique de Paxon se connecte déjà au port 8001 de cet ordinateur »
:   Dire Wolf est configuré comme [périphérique](page:devices) et écoute lui-même sur ce port. Choisissez-en un autre pour le serveur, par
    exemple 8002.

Le programme ne reçoit rien
:   Vérifiez que la page l’indique comme connecté, et comparez le numéro de port. Certains programmes comptent à partir de 0, d’autres à
    partir de 1.

Le programme n’émet pas
:   Le canal radio doit être prêt dans Paxon. Si la trame apparaît dans le moniteur, Paxon l’a émise.

Le programme n’établit pas de connexion
:   Les connexions par la couche 2 de Paxon exigent le **Serveur AGWPE**. Vérifiez le numéro de port et, dans le moniteur, si le `SABM`
    est émis et reçoit une réponse.

Le programme n’est pas joignable
:   Il doit déclarer son indicatif, et celui-ci ne doit pas être enregistré dans Paxon.

Par un TNC en mode hôte ou FlexNet, le programme ne fait que recevoir
:   Ces périphériques n’acceptent que les trames UI contenant du texte, comme pour l’APRS, ainsi que les connexions par le **Serveur
    AGWPE**.

Un canal radio manque dans la liste
:   Les canaux radio des TNC en mode hôte et de FlexNet n’apparaissent que si le périphérique fonctionne.
