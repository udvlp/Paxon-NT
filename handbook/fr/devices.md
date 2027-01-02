Un *périphérique* relie Paxon à un canal radio ou à une station distante du réseau. Cette page décrit ce qui vaut pour tous les types ; le
choix du type est traité sous [Choix du périphérique](page:choose-device).

![La liste des périphériques : deux sont prêts, un a une erreur](scene:devices)

## Ajouter des périphériques {#add}

1. Choisissez **Outils › Paramètres › Périphériques** et cliquez sur **Ajouter** (le plus).
2. Choisissez le type de périphérique.
3. Réglez les propriétés et validez avec **OK**.
4. Cliquez sur **Appliquer**. C’est seulement alors que Paxon ouvre le périphérique ; le résultat figure dans la colonne **État**.

**Propriétés** rouvre les réglages. Sans coche, un périphérique reste enregistré mais désactivé.

::: since 4.0.4074
TXDELAY, persistance, slottime, duplex intégral et les paramètres de la page **AX.25** s’appliquent dès **Appliquer** ; les connexions en
cours sont conservées. Avec le soundmodem, cela vaut aussi pour le **Niveau d’émission** et l’accentuation de 2200 Hz. Paxon rouvre un modem
AATiS et un TNC avec IPKISS pour TXDELAY, persistance et slottime, et leurs connexions prennent fin.

Aucun périphérique n’a plus de champ TXTAIL, le maintien après la dernière trame est toujours de 0. Un TNC sait lui-même quand le dernier bit
est émis ; le soundmodem relâche le PTT dès que la carte son a tout restitué.
:::

## État {#status}

| État | Signification |
|---|---|
| **Prêt** | périphérique ouvert |
| **Erreur** | avec l’indication de la cause, voir [Dépannage](page:help#devices) |
| **Désactivé** | case non cochée |
| **Inactif** | ajouté récemment, pas encore ouvert avec **Appliquer** |

L’icône d’antenne à droite dans la barre de menus résume l’état et ouvre cette page.

**Prêt** se rapporte à l’interface avec le périphérique, pas à la liaison radio. Avec KISS et AXUDP, Paxon ne remarque pas un partenaire
muet, car ces deux protocoles ne prévoient aucun retour d’information.

## Vérifier {#check}

::: since 4.0.4066
**Vérifier** montre ce que Paxon peut constater sur le périphérique choisi sans émettre, et tient ces indications à jour. Sous la liste
figure ce qu’il faut faire pour le point choisi. Le périphérique est vérifié tel qu’il a été réglé en dernier avec **Appliquer**.

![Vérification d’un soundmodem dont l’enregistrement est saturé](scene:port-check)

| Point | Ce qui est vérifié |
|---|---|
| **Périphérique** | si l’interface, la carte son ou la connexion réseau est ouverte |
| **TNC** | si le TNC répond ; avec KISS et IPKISS, seule une trame reçue le montre |
| **Niveau** | avec le soundmodem, si la dernière trame avait au moins -30 dB et si l’enregistrement n’est ni muet ni saturé |
| **Canal** | si le canal est occupé sans pause depuis au moins 3 minutes |
| **Endommagé** | avec le soundmodem, la part de trames endommagées, 20 % au plus ; à partir de 20 trames |
| **Entendu** | le nombre de stations dans la dernière heure |
| **Durée** | si Maxframe trames de 256 octets durent 10 s au plus, mais plus longtemps que TXDELAY |

**indécis** signifie que le point ne peut pas (encore) être jugé.

Les périphériques ne signalent pas si le PTT commute. La réponse à un ping le montre : entrez une station et cliquez sur
**Envoyer un ping**. Paxon envoie alors une trame TEST, voir [Ping](page:heard-follow#ping). Les TNC en mode hôte et PC/FlexNet ne le
peuvent pas.
:::

## Nom {#name}

Chaque périphérique peut recevoir un **Nom** dans ses propriétés, par exemple « 70 cm » ou l’indicatif du digipeater. Il figure dans la
liste après l’état et remplace dans le dialogue **Connecter** le port série ou l’adresse ; en mode hôte et avec PC/FlexNet, il suit le nom
du canal radio. Un nouveau nom prend effet avec **Appliquer**, les connexions en cours sont conservées.

## Ordre {#order}

Les boutons fléchés changent l’ordre. Il détermine la disposition dans le dialogue **Connecter** et le numéro du
périphérique dans le moniteur, à partir de `0`, si aucun autre [numéro de port](page:paxnet-ports#numbers) n’est donné au canal radio.

::: since 4.0.4070
Un périphérique se déplace aussi à la souris vers une autre place de la liste. `Esc` interrompt le déplacement.
:::

## Plusieurs périphériques {#several}

Il peut y avoir jusqu’à 32 périphériques. Peuvent utiliser en commun

- plusieurs périphériques AXUDP un port UDP local, avec des stations distantes différentes,
- plusieurs périphériques KISS, 6PACK ou SRP un port série, avec des numéros différents, mais le même débit et le même contrôle RTS/CTS,
- plusieurs soundmodems une [carte son](page:soundmodem#shared), par exemple deux transceivers sur les canaux gauche et droit, ou 1200 et
  9600 bit/s sur un seul.

D’autres programmes ne peuvent pas utiliser en même temps un port série ouvert par Paxon. Paxon met à leur disposition un [serveur KISS et
un serveur AGWPE](page:other-programs).

::: since 4.0.4074
Si deux périphériques entendent le même canal radio, par exemple un soundmodem et le TNC d’un portatif, un seul répond. Une connexion reste
sur le périphérique qui l’a acceptée ; l’autre écoute. Si le premier n’entend plus la station distante, l’autre accepte sa troisième demande
de connexion. Paxon reconnaît le canal commun à ce que les deux reçoivent les mêmes trames ; il n’y a rien à régler. Font exception les
périphériques qui ont leur propre couche 2 (mode hôte, FlexNet), car ils répondent eux-mêmes.
:::

## Ports série {#serial-ports}

Les propriétés énumèrent les ports présents. Pour trouver un adaptateur USB, comparez la liste avant et après l’avoir branché.

::: since 4.0.4074
Un périphérique branché pendant que les propriétés sont ouvertes apparaît de lui-même dans la liste après quelques secondes, y compris les
cartes son, les puces audio pour le PTT et les modems AATiS.
:::

| Système | Exemple |
|---|---|
| Linux | `/dev/ttyUSB0`, `/dev/ttyACM0` |
| macOS | `/dev/cu.usbserial-1420` |
| Windows | `COM3` |

Sous Linux, l’utilisateur doit appartenir au groupe `dialout` (Arch Linux : `uucp`). La modification prend effet à l’ouverture de session
suivante :

```
sudo usermod -aG dialout $USER
```

## Paramètres AX.25 {#ax25}

Pour les périphériques dont la couche 2 fonctionne dans Paxon, les propriétés contiennent la page **AX.25**. Les paramètres et leur effet
sont décrits sous [AX.25 et inspecteur de liaison](page:ax25).

## Calibrer {#calibrate}

**Calibrer** émet pendant une minute, ou jusqu’à **Arrêter**, un signal de test pour régler l’excursion. Cette fonction existe pour
[6PACK](page:sixpack#calibrate), SRP et PR430, quand le périphérique fonctionne. Avec le soundmodem, le [signal de
test](page:soundmodem#test-signals) est au choix.

## Extensions {#extensions}

::: since 4.0.4067
Une *extension* apporte un modem supplémentaire qui ne fait pas partie de Paxon. C’est un dossier avec un programme pour chaque système :

1. Créez le dossier `extensions` dans le [dossier des paramètres](page:reference#files) s’il n’existe pas encore.
2. Copiez-y le dossier de l’extension et rouvrez **Outils › Paramètres**.
3. L’extension figure maintenant sous son nom dans **Ajouter**. Ses propres réglages sont sur la première page des propriétés.

Le programme s’exécute avec les droits de Paxon. N’utilisez que des extensions dont l’origine est sûre.

Une [sauvegarde](page:backup) ne contient pas d’extensions.
:::

## Supprimer des périphériques {#remove}

**Supprimer** (la croix) efface le périphérique sélectionné. Les connexions qui passent par lui se terminent avec **Appliquer**.
