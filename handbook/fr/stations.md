La base de données des stations contient pour chaque station distante un nom, un type et des notes, ainsi que les paramètres qui diffèrent
pour elle des paramètres généraux.

![La base de données des stations avec l’entrée DB0XYZ](scene:stations)

## Créer des entrées {#add}

1. Choisissez **Outils › Stations** ou **Stations** dans la barre d’outils.
2. Cliquez sur **Ajouter** et saisissez l’indicatif.
3. Complétez à droite les indications voulues ; elles s’appliquent aussitôt.

Une entrée sans SSID vaut pour tous les SSID de l’indicatif, sauf ceux qui ont leur propre entrée.

::: since 4.0.4062
Si une connexion existe sur le canal actif, l’entrée de la station distante est sélectionnée à l’ouverture. Si elle n’en a pas, son
indicatif figure déjà dans le champ de saisie après **Ajouter**.
:::

## Nom, type, notes {#general}

**Nom**
:   Remplace `%n` dans les [textes](page:texts#placeholders) et figure dans l’info-bulle de l’indicatif dans la console. La station
    distante peut l’inscrire elle-même avec `//name`.

**Type**
:   **Terminal**, **BBS**, **Digi**, **Convers** ou **Cluster**. Avec **Automatique**, Paxon le déduit des premières lignes. Du type
    dépendent l’exécution des [commandes à distance](page:remote-commands) et la [réception automatique](page:receive-files#automatic) des
    fichiers. S’il est mal reconnu, fixez-le ici.

**Notes**
:   Texte libre, par exemple fréquence, exploitant et commandes.

**Pare-feu**
:   Comportement pour les connexions de cette station, voir [Connexions entrantes](page:incoming#per-station).

**Langue**
:   Langue dans laquelle Paxon envoie ses textes à cette station : accueil et au revoir, tant qu’ils n’ont pas été modifiés, et réponses
    aux [commandes à distance](page:remote-commands). **Comme Paxon** désigne la langue du programme. Vos propres textes restent tels
    quels.

::: since 4.0.4069
Un changement de **Type** prend effet aussitôt, y compris pour une connexion en cours avec exactement cet indicatif.
:::

## Paramètres particuliers {#own}

Les autres pages correspondent à celles des paramètres généraux, mais ne valent que pour cette station :

- **Mots de passe** : identifications auxquelles Paxon répond, voir [Mots de passe](page:passwords).
- **Textes** : accueil et au revoir propres à la station. Avec **Envoyer le texte par défaut avant**, le texte général est envoyé d’abord.
- **Télécommande** : commandes autorisées.
- **Sons** : avec **Son spécifique**, des sons différents, par exemple à l’établissement d’une connexion.

## Supprimer des entrées {#remove}

**Supprimer** efface la station avec toutes ses indications, après confirmation. La base de données fait partie de chaque
[sauvegarde](page:backup).
