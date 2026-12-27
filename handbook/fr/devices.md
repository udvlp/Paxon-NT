Un *périphérique* relie Paxon à un canal radio ou à une station distante du réseau. Cette page décrit ce qui vaut pour tous les types ; le
choix du type est traité sous [Choix du périphérique](page:choose-device).

![La liste des périphériques : deux sont prêts, un a une erreur](scene:devices)

## Ajouter des périphériques {#add}

1. Choisissez **Outils › Paramètres › Périphériques** et cliquez sur **Ajouter** (plus vert sous la liste).
2. Choisissez le type de périphérique.
3. Réglez les propriétés et validez avec **OK**.
4. Cliquez sur **Appliquer**. C’est seulement alors que Paxon ouvre le périphérique ; le résultat figure dans la colonne **État**.

**Propriétés** rouvre les réglages. Sans coche, un périphérique reste enregistré mais désactivé.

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

## Nom {#name}

Chaque périphérique peut recevoir un **Nom** dans ses propriétés, par exemple « 70 cm » ou l’indicatif du digipeater. Il figure dans la
liste après l’état et remplace dans le dialogue **Connecter** le port série ou l’adresse ; en mode hôte et avec PC/FlexNet, il suit le nom
du canal radio. Un nouveau nom prend effet avec **Appliquer**, les connexions en cours sont conservées.

## Ordre {#order}

Les boutons fléchés sous la liste changent l’ordre. Il détermine la disposition dans le dialogue **Connecter** et le numéro du
périphérique dans le moniteur, à partir de `0`, si aucun autre [numéro de port](page:paxnet-ports#numbers) n’est donné au canal radio.

## Plusieurs périphériques {#several}

Il peut y avoir jusqu’à 32 périphériques. Peuvent utiliser en commun

- plusieurs périphériques AXUDP un port UDP local, avec des stations distantes différentes,
- plusieurs périphériques KISS, 6PACK ou SRP un port série, avec des numéros différents, mais le même débit et le même contrôle RTS/CTS,
- plusieurs soundmodems une [carte son](page:soundmodem#shared), par exemple deux transceivers sur les canaux gauche et droit, ou 1200 et
  9600 bit/s sur un seul.

D’autres programmes ne peuvent pas utiliser en même temps un port série ouvert par Paxon. Paxon met à leur disposition un [serveur KISS et
un serveur AGWPE](page:other-programs).

## Ports série {#serial-ports}

Les propriétés énumèrent les ports présents. Pour trouver un adaptateur USB, comparez la liste avant et après l’avoir branché.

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

## Supprimer des périphériques {#remove}

**Supprimer** (croix rouge) efface le périphérique sélectionné. Les connexions qui passent par lui se terminent avec **Appliquer**.
