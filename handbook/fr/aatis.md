Les modems USB de l’AATiS (Arbeitskreis Amateurfunk und Telekommunikation in der Schule) fonctionnent comme périphériques HID, sans pilote
ni port série. La couche 2 et l’accès au canal fonctionnent dans Paxon.

## Matériel adapté {#hardware}

| Matériel | Modes |
|---|---|
| AATiS AS296 | 1200 bauds AFSK, 4800 et 9600 bauds FSK |
| AATiS AS607 | comme l’AS296 |

Le transceiver PR430 a son [propre type de périphérique](page:pr430).

## Prérequis {#needs}

- modem avec câble USB,
- raccordement au transceiver ; pour 4800 et 9600 bauds, une prise de données avec accès direct au discriminateur et au modulateur.

## Configuration {#setup}

1. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `AATiS`.
2. **Modem** reste vide s’il n’y a qu’un modem, sinon choisissez-le dans la liste.
3. Choisissez le **Mode**.
4. Cliquez sur **OK**, puis sur **Appliquer**.

| Mode | Usage |
|---|---|
| `1200` | AFSK, courant sur 2 m |
| `9600`, `4800` | FSK, courant sur 70 cm |
| `9600/1200`, `1200/9600` | trafic par satellite avec des débits différents en montée et en descente |

L’état indique le modem, le mode et la version du firmware.

## Droit d’accès sous Linux {#linux}

L’accès au périphérique HID exige une règle udev. Les paquets pour Debian, Fedora et Arch l’installent ; avec le `tar.gz`, copiez-la à la
main, puis rebranchez le modem :

```
sudo cp 70-paxon-aatis.rules /etc/udev/rules.d/
```

## Dépannage {#trouble}

Le modem n’est pas trouvé
:   Rebranchez-le. Sous Linux, vérifiez le [droit d’accès](page:aatis#linux). Aucun autre programme ne doit avoir ouvert le modem.

La station distante ne répond pas
:   Vérifiez la ligne PTT, l’excursion et le TXDELAY ; la valeur par défaut est 25, soit 250 ms.

Aucune réception
:   Ouvrez le squelch et vérifiez le **Mode**.
