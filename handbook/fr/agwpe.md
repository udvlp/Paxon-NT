Par le protocole TCP d’AGW Packet Engine, Paxon utilise les canaux radio d’autres programmes. Les trames AX.25 sont transmises en entier ;
la couche 2 fonctionne dans Paxon.

## Programmes adaptés {#hardware}

| Programme | Port TCP |
|---|---|
| AGW Packet Engine et Packet Engine Pro | 8000 |
| SoundModem d’UZ7HO | 8000, à activer dans ses paramètres |
| Dire Wolf | 8000 ; préférez le type de périphérique [KISS sur TCP](page:direwolf) |

Si un programme propose aussi KISS sur TCP, préférez [KISS](page:direwolf#hardware).

Ce type de périphérique n’a pas encore été essayé avec un véritable serveur AGWPE ; vos retours sont les bienvenus.

## Prérequis {#needs}

- un programme configuré avec serveur AGWPE,
- son adresse et son port TCP.

## Configuration {#setup}

1. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `AGWPE`.
2. Indiquez **Hôte** et **Port TCP** ; `localhost` désigne votre propre ordinateur.
3. Sous **Port radio du serveur**, choisissez le canal radio, à partir de 1.
4. Cliquez sur **OK**, puis sur **Appliquer**.

## Paramètres {#settings}

| Réglage | Signification |
|---|---|
| **Port radio du serveur** | canal radio dans l’autre programme ; un périphérique par canal |
| **Utilisateur**, **Mot de passe** | seulement si le serveur exige une identification |

Le TXDELAY et l’accès au canal se règlent dans l’autre programme.

::: warning
L’utilisateur et le mot de passe sont transmis en clair. Ne les utilisez que dans des réseaux sûrs et pas pour d’autres accès.
:::

## Dépannage {#trouble}

« Le serveur ne répond pas (vérifier l’utilisateur et le mot de passe) »
:   L’identification manque ou a été refusée.

« Le serveur n’a pas de port radio … »
:   Le **Port radio du serveur** est supérieur au nombre de ses canaux.

« Ce n’est pas un serveur AGWPE (vérifier le port TCP) »
:   Un autre programme répond sur ce port, souvent le serveur KISS sur 8001.

Le périphérique ne devient pas prêt
:   Paxon essaie de nouveau toutes les 5 secondes, l’état en donne la raison. Vérifiez que le programme fonctionne et que son serveur
    AGWPE est activé. Sur un autre ordinateur, le pare-feu doit autoriser le port.
