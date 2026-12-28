Au premier démarrage, il faut choisir la langue et la recherche de mises à jour, puis enregistrer l’indicatif et au moins un
[périphérique](page:choose-device).

## Langue {#language}

Paxon reprend la langue du système si c’est l’allemand ou l’anglais ; sinon, il en propose sept : allemand, anglais, espagnol, français,
italien, néerlandais et portugais. Elle se change sous **Outils › Langue**, sans redémarrage. Paxon l’emploie aussi pour
ses textes aux stations, comme les réponses aux [commandes à distance](page:remote-commands) ; la
[base de données des stations](page:stations#general) en fixe une autre pour certaines stations.
Sous Linux, la locale `C` compte comme anglais, même si aucune n’est définie.

## Recherche de nouvelles versions {#consent}

Avec votre accord, Paxon demande à GitHub la version la plus récente à chaque démarrage, puis toutes les heures. Seules l’adresse IP et la
version du programme sont transmises. Sans votre accord, Paxon ne demande que si vous choisissez **Info › Rechercher des mises à jour** ;
ce réglage se change sous **Outils › Paramètres › Avancé**.

::: since 4.0.4066
La question s’affiche au premier démarrage dans un bandeau au-dessus de la console, jusqu’à ce que vous y répondiez par **Oui** ou **Non**.

![La demande d’accord](scene:update-question)
:::

## Indicatifs propres {#callsign}

1. Choisissez **Outils › Paramètres**, page **Général**.
2. Sous **Mes indicatifs**, cliquez sur **Ajouter**.
3. Sous **Indicatif**, saisissez l’indicatif sans SSID, par exemple `DL1ABC`.
4. Sous **SSIDs**, cochez les SSID que Paxon peut utiliser.
5. Validez avec **OK**, puis validez aussi les paramètres.

![L’indicatif propre avec trois SSID](scene:own-callsign)

Paxon appelle sous ces indicatifs et accepte les connexions qui leur sont adressées.

## SSID {#ssid}

Le SSID (0 à 15) fait partie de l’adresse AX.25 et distingue plusieurs stations sous un même indicatif. `DL1ABC` et `DL1ABC-0` sont la
même adresse.

Une connexion est déterminée par le canal radio, l’indicatif source et l’indicatif de destination. Plusieurs connexions simultanées avec
la même station distante exigent donc des SSID propres différents. Si d’autres programmes fonctionnent sur le même canal sous votre
indicatif, par exemple pour l’APRS, il leur faut aussi un SSID à eux.
