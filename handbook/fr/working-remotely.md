Une fois l’ordinateur radio ajouté, la fenêtre travaille avec le core de celui-ci. L’utilisation et les dialogues sont les mêmes qu’en
local ; il y a des différences pour les fichiers, l’usage de plusieurs fenêtres et les coupures de liaison.

## Changer d’ordinateur {#switch}

Le nom à droite dans la barre de menus ouvre la liste des ordinateurs. Au clavier, `Ctrl` et la touche à gauche du `1` l’ouvrent.

![La liste des ordinateurs dans la barre de menus](scene:computers)

- La première entrée est votre propre ordinateur, reconnaissable à la mention « (local) ».
- Un écran à côté du nom désigne votre propre ordinateur, un globe un autre ordinateur.
- Le point sur l’icône est vert quand la liaison est établie, sinon rouge.
- L’info-bulle indique la version, le mode, la durée de fonctionnement, le nombre de fenêtres ainsi que l’adresse et la connexion au
  relais.

Lors du changement, les connexions radio des deux ordinateurs sont conservées, à condition que le core y [continue sans
fenêtre](page:without-window). Au prochain démarrage, Paxon se connecte au dernier ordinateur choisi.
La fenêtre tient les listes du dialogue **Connecter** séparément pour chaque ordinateur.

## Envoyer des fichiers {#send}

[Envoyer des fichiers](page:send-files) choisit les fichiers sur le portable. Paxon les charge d’abord sur l’ordinateur radio ; la barre
d’état montre la progression. Le transfert par radio commence ensuite. Une coupure de la liaison avec le portable n’a dès lors plus d’effet
sur lui. Si la station distante se déconnecte pendant l’envoi vers l’ordinateur radio, Paxon ne transmet pas le fichier et le signale.

## Récupérer des fichiers {#fetch}

Les fichiers reçus se trouvent sur l’ordinateur radio. « Fichiers sur … » dans le menu **Fichier** affiche ses dossiers, en commençant par
le dossier de réception :

1. Choisissez le fichier ; **Dossier parent** mène aux autres dossiers et lecteurs.
2. Cliquez sur **Télécharger** et choisissez l’emplacement sur le portable.

![Le dossier de réception de l’ordinateur radio](scene:computer-files)

Les fichiers de clés ne peuvent pas être téléchargés. La même vue apparaît quand vous choisissez un dossier dans les paramètres, puisque
celui-ci se trouve sur l’ordinateur radio.

## Plusieurs fenêtres {#windows}

Plusieurs fenêtres peuvent travailler en même temps avec un core, par exemple une sur l’ordinateur radio et une sur le portable. Toutes
montrent les mêmes connexions, consoles et paramètres ; le texte émis apparaît partout. La zone de saisie appartient à chaque fenêtre.

Si deux fenêtres modifient les paramètres en même temps, c’est la première modification qui vaut. L’autre fenêtre indique de quel
ordinateur elle vient et reprend le nouvel état ; répétez alors votre modification.

Sur un même ordinateur, relancer le programme n’ouvre une deuxième fenêtre que si l’option **Relancer Paxon ouvre une autre fenêtre avec
les mêmes connexions** est activée sous **Fonctionnement sans fenêtre**.

## Liaison interrompue {#interrupted}

Si la liaison avec l’ordinateur radio est coupée, un avis apparaît au-dessus des consoles après trois secondes :

![Avis signalant la coupure de la liaison avec l’ordinateur radio](scene:link-lost)

- Paxon se reconnecte lui-même, au bout du compte toutes les dix secondes. **Réessayer maintenant** déclenche aussitôt un essai.
- **Travailler sur cet ordinateur** passe au core local.
- Pendant ce temps, l’ordinateur radio poursuit les connexions radio et les transferts en cours. Après la reconnexion, les consoles
  affichent le texte reçu entre-temps.
- Les lignes saisies pendant la coupure ne sont pas envoyées, même après coup. L’avis en indique le nombre.

Si l’ordinateur radio n’est pas joignable au démarrage du programme, Paxon réessaie tant que la question reste ouverte. **Travailler sur
cet ordinateur** démarre à la place le core local.

## Restrictions {#limits}

- Les services s’installent sur l’ordinateur radio lui-même, pas depuis le portable. Pour les accès, voir
  [Ordinateurs autorisés](page:manage-access#allowed).
- **Fichier › Sauvegarde** ne couvre que votre propre ordinateur. L’ordinateur radio se sauvegarde sur place ou avec
  [`paxon-core --backup`](page:server#backup).
- Chaque fenêtre joue les sons et affiche les notifications selon ses propres paramètres.

## Dépannage {#trouble}

La liaison est coupée à plusieurs reprises
:   Vérifiez le Wi-Fi et les fonctions d’économie d’énergie des deux ordinateurs. L’ordinateur radio ne doit pas passer en veille.

« … ne connaît plus cet ordinateur »
:   La clé a été bloquée ou remplacée. Autorisez de nouveau l’ordinateur là-bas et inscrivez la nouvelle ligne d’accès avec **Saisir un
    nouvel accès**.

« Paxon sur l’autre ordinateur est trop ancien … »
:   La fonction exige une version plus récente sur l’ordinateur radio ; voir [Mettre à jour l’autre côté](page:manage-access#update).
