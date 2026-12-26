Cette page montre un déroulement complet : connexion à un digipeater, commande, déconnexion. Dans l’exemple, `DL1ABC` appelle le
digipeater `DB0XYZ`.

## Prérequis {#before}

- un indicatif propre sous **Outils › Paramètres › Général**,
- un périphérique prêt à fonctionner sous **Outils › Paramètres › Périphériques**.

L’icône d’antenne à droite dans la barre de menus porte un point vert quand tous les périphériques sont prêts. Si le point est rouge,
l’info-bulle nomme le périphérique concerné et la cause.

## Connexion {#connect}

1. Choisissez un canal libre dans la barre des canaux.
2. Choisissez **Connexion › Connecter** ou **Connecter** dans la barre d’outils.
3. Sous **Station**, saisissez l’indicatif : `DB0XYZ`.
4. Sous **Mon indicatif**, choisissez l’indicatif et le SSID.
5. Sous **Canaux**, choisissez le canal radio.
6. Cliquez sur **OK**.

![Le dialogue « Connecter » avec la station DB0XYZ](scene:connect)

Paxon émet `SABM`, la barre d’état affiche **Connexion...**. À la réception du `UA` de la station distante, la connexion est établie :

```
DL1ABC : Connecté à DB0XYZ
```

::: tip
Les digipeaters du chemin se placent après la destination : `DB0XYZ DB0ABC` appelle `DB0XYZ` via `DB0ABC`, voir [Station et
chemin](page:connecting#path).
:::

## Commandes à la station distante {#command}

Ce que vous tapez dans la zone de saisie sous la console part avec `Entrée`. Le jeu de commandes dépend du logiciel de la station
distante ; sur la plupart des digipeaters, `h` donne un aperçu et `mh` les dernières stations entendues.

![Connecté à DB0XYZ, la commande mh et sa réponse](scene:main-connected)

Dans la console, le texte émis est en rouge, le texte reçu en bleu. Le [moniteur](page:monitor) affiche les trames correspondantes avec
les acquittements et les répétitions.

## Déconnexion {#disconnect}

**Connexion › Déconnecter** ou **Déconnecter** dans la barre d’outils émet `DISC`. Après la confirmation, la console indique :

```
DL1ABC : Déconnecté de DB0XYZ
```

La plupart des digipeaters déconnectent aussi à la commande `q`. Le texte reste dans la console.

## Dépannage {#trouble}

« Liaison coupée » après un long **Connexion...**
:   Aucun `SABM` n’a reçu de réponse ; par défaut, Paxon fait dix essais. Vérifiez la fréquence, le décalage, le débit, l’indicatif avec
    son SSID et le PTT.

L’émetteur passe en émission, mais aucune réponse n’arrive
:   Vérifiez dans le moniteur si vous décodez la station distante. Si oui, le problème vient le plus souvent du signal émis :
    surmodulation, excursion trop faible ou TXDELAY trop court.

« Occupé »
:   La station distante a refusé le `SABM` avec `DM`, par exemple parce qu’aucun canal n’est libre ou que le SSID n’est pas desservi.

Aucun canal radio ne figure sous **Canaux**
:   Aucun périphérique n’est prêt. Un clic sur l’icône d’antenne ouvre la page **Périphériques**.

**Choisir la destination UI** s’ouvre au lieu de **Connecter**
:   Le moniteur est sélectionné dans la barre des canaux. Passez à un canal libre.
