Un *relais* met en relation des ordinateurs qui ne peuvent pas se joindre directement, par exemple derrière un NAT, un CGNAT ou sur le
réseau mobile. L’ordinateur radio et le portable établissent chacun une liaison sortante vers le relais ; redirection de port, DynDNS et
VPN deviennent inutiles. Dans le même réseau, le [chemin direct](page:lan) suffit.

![L’ordinateur radio et le portable se connectent au relais par des liaisons sortantes](drawing:relay)

## Prérequis {#needs}

- Paxon fonctionne sur l’ordinateur radio ; voir [Fonctionnement sans fenêtre](page:without-window).
- Les deux réseaux laissent passer le HTTPS sortant (port TCP 443).
- Le core ne se connecte au relais qu’après activation expresse.

## Préparer l’ordinateur radio {#radio-computer}

1. Cliquez à droite dans la barre de menus sur le nom de l’ordinateur et choisissez **Accessible depuis d’autres ordinateurs**.
2. Sur la page **Accès**, activez l’option **Aussi par Internet (relais)** et cliquez sur **Appliquer**.
3. Attendez que « Connecté au relais » s’affiche avec l’*ID de relais*.
4. Cliquez sur **Autoriser un ordinateur**, donnez un nom et cliquez sur **Autoriser**.
5. Transférez la ligne d’accès sur le portable.

![La page « Accès » avec le relais activé](scene:relay)

Le relais public `wss://relay.paxon.app` est réglé par défaut. Une autre adresse, par exemple celle d’un [relais propre](page:own-relay),
se saisit après un clic sur **Plus**.

::: tip
Activez le relais avant d’autoriser l’ordinateur. La ligne d’accès contient alors le relais et l’ID ; ils manquent dans un accès accordé
auparavant.
:::

## Préparer le portable {#laptop}

1. Cliquez à droite dans la barre de menus sur le nom de l’ordinateur et choisissez **Ajouter un autre ordinateur**.
2. Collez la ligne d’accès, ou choisissez une image du code avec **Image QR**.
3. Donnez un nom court et cliquez sur **OK**.

Si le portable se trouve par moments dans le même réseau, indiquez en plus l’adresse locale sous **À la main**. Paxon essaie d’abord
l’adresse, puis le relais.

Pour un accès antérieur à l’activation, **Relais** et **ID de relais** se complètent également sous **À la main** ; voir [Changer
l’accès](page:manage-access#change).

Sans installation sur le portable, un navigateur suffit ; voir [La fenêtre dans le navigateur](page:browser).

## Confidentialité {#privacy}

La liaison est chiffrée entre la fenêtre et le core. Le relais ne connaît aucune clé et ne peut lire ni indicatifs, ni textes, ni
fichiers. Il traite :

- les adresses IP des deux ordinateurs,
- l’ID de relais,
- la connexion et la déconnexion, le début et la durée des sessions ainsi que la quantité de données,
- le nom et la version des programmes des deux côtés, et s’ils proviennent d’une version publiée de Paxon.

Quiconque connaît l’ID de relais peut savoir si le core est connecté, mais ne peut pas l’atteindre sans clé. La [politique de
confidentialité](https://paxon.app/fr/confidentialite.html#relay) du relais public en donne les détails.

## Limites du relais public {#limits}

| Grandeur | Limite |
|---|---|
| sessions simultanées par core | 8 |
| débit par session et par sens | 256 kbit/s |
| quantité de données par core et par jour (UTC) | 200 Mo |

Pour le trafic packet, cela suffit ; pour de gros transferts de fichiers entre les ordinateurs, préférez le chemin direct.

## Dépannage {#trouble}

« Non connecté au relais »
:   Le message en donne la raison. Vérifiez l’accès à Internet, le DNS et l’adresse du relais ; elle commence par `wss://`. Le core répète
    lui-même la connexion.

« L’autre ordinateur est injoignable »
:   L’ordinateur radio n’est pas connecté au relais ou est éteint. Sans mode de fonctionnement en arrière-plan, Paxon s’y termine avec la
    dernière fenêtre.

« L’ID de relais n’est pas valide »
:   L’ID comporte 26 caractères. Reprenez-le dans le dialogue **Accessible depuis d’autres ordinateurs** de l’ordinateur radio.
