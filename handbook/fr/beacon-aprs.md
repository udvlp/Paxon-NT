Les balises sont émises en trames UI, une fois ou périodiquement, sous forme de texte ou de position APRS.

## Balise de texte {#text}

1. Choisissez **Connexion › Balise**, puis **Nouvelle** dans la liste des balises.
2. Choisissez le canal radio sous **Canal** et l’indicatif en dessous.
3. Laissez le type sur **Texte** et saisissez le texte.
4. **Envoyer** émet la balise une fois.

**Destination et digipeaters** contient la destination, `BEACON` par défaut, suivie au besoin du chemin par les digipeaters, comme pour
une [connexion](page:connecting#path).

## Position APRS {#aprs}

En Europe, l’APRS fonctionne surtout sur 144,800 MHz en AFSK à 1200 bit/s.

![Une balise comme position APRS](scene:beacon)

1. Choisissez **Connexion › Balise**, **Nouvelle**, puis **Position APRS**.
2. Sous **Lieu**, indiquez le locator, par exemple `JO40IC`, ou des coordonnées comme `50.1100 8.6800`. Avec le locator, seul le centre du
   carré est émis, si l’emplacement exact ne doit pas être publié.
3. Choisissez **Symbole** et **Commentaire**.
4. Contrôlez l’aperçu de la trame et cliquez sur **Envoyer**.

Le chemin par défaut est `APRS WIDE2-1`, soit une répétition par un digipeater. Pour les stations mobiles et portables de faible
puissance, `APRS WIDE1-1 WIDE2-1` est d’usage. Des chemins plus longs chargent inutilement le canal.

Utilisez pour l’APRS un autre SSID que pour les connexions.

## Émission périodique {#repeat}

**Répéter toutes les** fixe l’intervalle, de 1 à 1440 minutes. Pour les stations fixes, 30 minutes conviennent, pour les balises de texte
plutôt davantage.

Une icône à droite dans la barre de menus indique que des balises sont actives. La liste sous **Connexion › Balise** contient toutes les
balises périodiques avec la dernière et la prochaine émission. La case active et désactive une balise ; **Nouvelle**, **Modifier** et
**Supprimer** gèrent les entrées.

Les balises s’arrêtent avec le programme ; si Paxon continue sans fenêtre [en arrière-plan](page:connecting#quit), elles continuent elles
aussi. **Envoyer aussi après un redémarrage** les reprend au démarrage suivant. Dans les deux cas, l’émetteur fonctionne sans
surveillance.

Si, avec le soundmodem, un modem AATiS, 6PACK, TNC7multi ou PR430, une balise attend plus d’une minute que le canal se libère, cette émission est
supprimée.

## Variables {#variables}

Le texte et le commentaire sont évalués à nouveau à chaque émission :

| Variable | Valeur |
|---|---|
| `%T`, `%D` | heure, date |
| `%C` | indicatif propre |
| `%V`, `%U` | version et durée de fonctionnement de Paxon |
| `%(weather.txt)` | première ligne du fichier `weather.txt` dans le dossier `Beacons` à côté du fichier de paramètres |
| `%%` | signe pour cent |

::: since 4.0.4069
| Variable | Valeur |
|---|---|
| `%M` | indicatifs pour lesquels du courrier attend dans la BBS intégrée, sinon `none` |
:::

Si le fichier manque ou si sa première ligne est vide, l’émission est supprimée ; la liste en donne la raison.

## Recevoir l’APRS {#others}

Le [moniteur](page:monitor) décode les trames APRS :

- positions avec locator, cap et altitude, y compris les décimales de `!DAO!`,
- puissance, antenne et portée (`PHG`, `RNG`),
- statut et appareil des stations Mic-E, phrases NMEA brutes de récepteurs GPS,
- objets, messages, météo et télémétrie, celle-ci avec les valeurs telles qu’émises.

Il n’y a pas d’affichage sur carte ; un [programme APRS via Paxon](page:other-programs) s’en charge.

::: more
Pour émettre des trames UI à la main, passez par le moniteur : quand il est sélectionné, **Connecter** règle la destination et le chemin.
:::
