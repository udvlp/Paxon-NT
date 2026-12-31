La fenêtre de Paxon fonctionne aussi comme page web dans le navigateur d’un ordinateur : [desktop.paxon.app](https://desktop.paxon.app/). Rien
n’est installé. L’utilisation et les dialogues sont ceux de la fenêtre installée ; les périphériques et les connexions sont pris en charge par
le core sur l’*ordinateur radio*. Pour les téléphones et les tablettes, il y a à la place l’app [Paxon Remote](https://remote.paxon.app/).

## Prérequis {#needs}

- Un navigateur d’ordinateur à jour, avec JavaScript et WebAssembly.
- Sur l’ordinateur radio, Paxon NT à partir de la version 4.0.4037. Le core y continue aussi [sans fenêtre](page:without-window).
- Un chemin par `wss://`, en règle générale le [relais](page:relay). Une page chargée par HTTPS n’a pas le droit d’ouvrir des WebSockets non
  chiffrés (`ws://`) vers d’autres ordinateurs ; une adresse du [réseau local](page:lan) ne permet donc pas d’établir la liaison.

## Préparer l’accès {#setup}

Sur l’ordinateur radio :

1. [Activez le relais](page:relay#radio-computer).
2. Sous **Accessible depuis d’autres ordinateurs**, cliquez sur **Autoriser un ordinateur**, donnez un nom, par exemple `browser-laptop`, et
   cliquez sur **Autoriser**.
3. Transférez la ligne d’accès `paxon://connect?…` sur l’ordinateur où se trouve le navigateur.

Dans le navigateur :

4. Ouvrez [desktop.paxon.app](https://desktop.paxon.app/). Le dialogue **Ajouter un autre ordinateur** apparaît.
5. Collez la ligne sous **Ligne d’accès** avec `Ctrl+V`. La page ne la reprend pas d’elle-même dans le presse-papiers.
6. Cliquez sur **OK**. Paxon teste la liaison et passe à l’ordinateur radio.

Par la suite, la page se connecte d’elle-même au dernier ordinateur choisi. D’autres ordinateurs s’ajoutent [à droite dans la barre de
menus](page:working-remotely#switch), comme dans la fenêtre installée.

La ligne d’accès peut aussi être ajoutée à l’adresse après un `#` : `https://desktop.paxon.app/#paxon://connect?…`. Le navigateur ne transmet
pas cette partie au serveur web, et la page la retire aussitôt de la barre d’adresse.

::: warning
La ligne d’accès contient la clé et donne un [accès complet](page:remote-overview#security). Ne transmettez jamais l’adresse avec la ligne
ajoutée et n’en faites pas un signet. Chaque navigateur reçoit son propre accès, afin de pouvoir être bloqué séparément.
:::

## Données enregistrées {#storage}

Les paramètres de la fenêtre, les zones de saisie, la liste des ordinateurs et leurs clés se trouvent dans le stockage local du navigateur.
Si les données du site sont effacées, ils sont perdus ; les données de l’ordinateur radio ne sont pas touchées.

Sur l’ordinateur de quelqu’un d’autre :

1. Ouvrez la page dans une fenêtre privée et fermez celle-ci après usage.
2. Bloquez ensuite l’accès sur l’ordinateur radio sous **Ordinateurs autorisés** ; voir [Accès](page:manage-access#allowed).

## Fermeture et coupure {#interrupted}

C’est le core qui maintient les connexions radio. Elles sont conservées quand vous fermez ou rechargez la page ou que le réseau tombe, à
condition que le core [continue sans fenêtre](page:without-window). Après une coupure, la page se reconnecte d’elle-même ; les consoles
affichent alors le texte reçu entre-temps. Les lignes saisies pendant la coupure ne sont [pas envoyées](page:working-remotely#interrupted).

Paxon n’est actif que dans un seul onglet par navigateur. Un deuxième onglet propose de reprendre la fenêtre avec « L’utiliser ici » ; le
premier la cède alors.

## Différences avec la fenêtre installée {#differences}

| Fonction | Dans le navigateur |
|---|---|
| Dialogues | cadres à l’intérieur de la page |
| [Envoyer des fichiers](page:send-files) | sélecteur de fichiers du navigateur, ou glisser sur la fenêtre |
| Fichiers reçus | restent dans le dossier de réception de l’ordinateur radio ; à récupérer par [« Fichiers sur … »](page:working-remotely#fetch) |
| Fichiers que la fenêtre enregistre (texte d’une console, [enregistrement](page:monitor#record), fichiers récupérés) | téléchargements du navigateur |
| **Coller** dans le menu contextuel | le navigateur demande l’autorisation ; `Ctrl+V` n’en a pas besoin |
| Sons | seulement après le premier clic dans la page ; un fichier son personnel de plus de 1 Mo ne reste que jusqu’à la fermeture de la page |
| Notifications | après autorisation ; le navigateur la demande à l’activation ou à la première notification |
| Touches du navigateur | `Ctrl+W`, `Ctrl+N` et `Ctrl+T` n’arrivent pas à Paxon |
| Mise à jour | sans objet ; la page est toujours la version la plus récente et charge celle qui convient à un core dont le protocole est plus ancien |

Ne sont pas compris :

- un core propre avec des périphériques, ni l’installation de services,
- la [sauvegarde](page:backup) et la recherche de nouvelles versions,
- la signature avec [PGP](page:pgp) ; l’ordinateur radio continue de vérifier les signatures reçues,
- la [mise à jour de l’autre côté](page:manage-access#update).

## Dépannage {#trouble}

« L’autre ordinateur est injoignable »
:   L’ordinateur radio est éteint ou n’est pas connecté au relais, ou l’accès ne contient qu’une adresse. Activez le relais, autorisez ensuite
    de nouveau le navigateur sous le même nom et utilisez la nouvelle ligne d’accès.

« La ligne d’accès ne contient pas de relais… » ; **OK** reste grisé
:   Le relais n’était pas activé sur l’ordinateur radio au moment de l’autorisation. Activez-le, autorisez ensuite de nouveau le navigateur sous
    le même nom et utilisez la nouvelle ligne d’accès.

« L’autre ordinateur ne connaît pas cette clé »
:   L’accès a été bloqué, ou accordé de nouveau sous le même nom. Autorisez de nouveau le navigateur.

« Paxon sur l’autre ordinateur est trop ancien … »
:   L’ordinateur radio utilise une version antérieure à 4.0.4037. Mettez-la à jour sur place.

« Paxon est déjà ouvert dans un autre onglet. »
:   « L’utiliser ici » amène la fenêtre dans cet onglet.

« Paxon s’est arrêté à cause d’une erreur. »
:   « Recharger » relance la fenêtre. Les connexions radio sont conservées.

La page demande un accès à chaque ouverture
:   Le navigateur efface les données du site à la fermeture, ou la fenêtre est une fenêtre privée.

Pas de sons ni de notifications
:   Cliquez une fois dans la page. Vérifiez dans les paramètres du navigateur si la page a le droit d’afficher des notifications et d’émettre
    du son.
