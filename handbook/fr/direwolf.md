Ce type de périphérique relie Paxon en KISS sur TCP à Dire Wolf ou à un autre modem logiciel, en local ou sur un autre ordinateur. La
couche 2 fonctionne dans Paxon.

::: since 4.0.4070
Ce type de périphérique s’appelle `KISS sur TCP` ; jusqu’à la version 4.0.4069, c’était `Direwolf`.
:::

Pour exploiter simplement une carte son, Dire Wolf n’est pas nécessaire ; Paxon a pour cela son propre [soundmodem](page:soundmodem).

## Programmes adaptés {#hardware}

| Programme | Port TCP |
|---|---|
| Dire Wolf | 8001 |
| SoundModem d’UZ7HO | 8100, à activer dans ses paramètres |
| QtSoundModem | selon ses paramètres |
| `ser2net` avec un TNC KISS | selon sa configuration |

Ce type de périphérique a été développé pour Dire Wolf. Il n’a pas encore été essayé avec les programmes cités eux-mêmes.

## Prérequis {#needs}

- un modem logiciel configuré,
- l’adresse et le port TCP de son serveur KISS.

## Configuration {#setup}

![Les propriétés d’un périphérique pour KISS sur TCP](scene:direwolf)

1. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `KISS sur TCP`.
2. Sous **Hôte**, indiquez l’adresse ou le nom ; `localhost` désigne votre propre ordinateur.
3. **Port KISS** choisit le canal radio du programme, à partir de 0.
4. Cliquez sur **OK**, puis sur **Appliquer**.

À partir de Dire Wolf 1.7, l’état en indique la version. Si le serveur n’est pas joignable, Paxon répète la tentative de connexion toutes
les cinq secondes.

## Démarrer Dire Wolf automatiquement {#start}

1. Activez **Démarrer Direwolf s’il ne tourne pas sur cet ordinateur**.
2. Sous **Programme**, indiquez le chemin complet si `direwolf` ne se trouve pas dans le chemin de recherche.
3. Sous **Fichier de configuration**, indiquez le `direwolf.conf`.

Sous Windows, Dire Wolf fonctionne dans sa propre fenêtre de console. Il continue après l’arrêt de Paxon. S’il plante, Paxon le relance,
une fois par minute au plus.

## Paramètres {#settings}

| Réglage | Signification |
|---|---|
| **Envoyer les paramètres** | transmet TXDELAY, persistance et slottime ; sans coche, les valeurs de `direwolf.conf` s’appliquent |
| **TXDELAY** | délai après le passage en émission, en unités de 10 ms ; 30 correspond à 300 ms |

## Dépannage {#trouble}

Le périphérique ne devient pas prêt
:   Vérifiez que le programme fonctionne et que le port est juste ; pour Dire Wolf, il figure dans `direwolf.conf` sous `KISSPORT`. Sur un
    autre ordinateur, le pare-feu doit l’autoriser.

Dire Wolf ne démarre pas
:   Vérifiez le chemin du programme et lancez Dire Wolf avec le même fichier de configuration dans un terminal, pour voir le message
    d’erreur.

L’émetteur ne passe pas en émission
:   C’est Dire Wolf qui commande le PTT ; vérifiez la ligne `PTT` dans `direwolf.conf`.
