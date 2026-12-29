Par défaut, Paxon se termine avec la dernière fenêtre. Pour une exploitation à distance ou sans surveillance, le core peut fonctionner
indépendamment d’elle.

## Fixer le mode {#modes}

1. Cliquez à droite dans la barre de menus sur le nom de l’ordinateur et choisissez **Accessible depuis d’autres ordinateurs**.
2. Sur la page **Fonctionnement sans fenêtre**, choisissez l’un des quatre modes.
3. Cliquez sur **OK** ou **Appliquer**.

![La page « Fonctionnement sans fenêtre » avec les quatre modes](scene:without-window)

**seulement tant qu’une fenêtre est ouverte**
:   Réglage par défaut. En quittant, Paxon enregistre les connexions ouvertes et les poursuit au prochain démarrage, si la station
    distante maintient encore la liaison. Si [PaxNet](page:paxnet-overview) est activé, le core continue jusqu’à la fermeture de la
    session.

**après la fermeture, jusqu’à votre déconnexion**
:   Après la dernière fenêtre, le core reste actif en arrière-plan. Une nouvelle fenêtre reprend les connexions établies.

**dès votre ouverture de session, même sans fenêtre (service pour vous)**
:   Le core démarre avec votre session et utilise les paramètres, les droits et la carte son de votre compte utilisateur.

**dès le démarrage de l’ordinateur, même sans session (service de l’ordinateur)**
:   Le core démarre avec le système. Ce mode convient à un ordinateur radio sur lequel personne n’ouvre de session.

En dessous, « Maintenant » indique le mode actuel, la durée de fonctionnement et le nombre de fenêtres. Quand vous changez de mode, Paxon
supprime le service précédent ; les données de celui-ci sont conservées.

## Service pour vous {#user-service}

| Système | Réalisation |
|---|---|
| Linux | unité systemd `paxon-core.service` de l’utilisateur |
| macOS | LaunchAgent `app.paxon.core`, dans les réglages du système sous les ouvertures automatiques |
| Windows | tâche à l’ouverture de session |

systemd arrête les services d’un utilisateur avec sa dernière session. Pour que le core continue au-delà, exécutez
`loginctl enable-linger`.

## Service de l’ordinateur {#system-service}

L’installation exige des droits d’administrateur. Le service travaille sous son propre compte et reprend les paramètres, les stations et
les textes dans son dossier de données :

| Système | Dossier de données | Accès pour les fenêtres de cet ordinateur |
|---|---|---|
| Linux | `/var/lib/paxon` | membres du groupe `paxon` |
| macOS | `/Library/Application Support/Paxon NT` | membres du groupe `_paxon` |
| Windows | `%ProgramData%\Paxon NT` | l’utilisateur qui a installé le service |

Sous Linux et macOS, Paxon ajoute votre compte au groupe ; cela prend effet à l’ouverture de session suivante. Avec le service, le dossier
de réception et le dossier des commandes à distance se trouvent eux aussi dans le dossier de données (`received` pour les fichiers reçus).

Si le service a encore des données d’une installation précédente, Paxon demande si les données actuelles doivent les remplacer. Les données
remplacées restent dans le sous-dossier `before <date>` du dossier de données, y compris les clés d’autres ordinateurs ; le service ne les
connaît alors plus.

Une fenêtre qui utilise le fichier de paramètres standard travaille ensuite avec le service en cours, au lieu de démarrer son propre core.
Sous Windows, le service s’appelle `PaxonCore`, fonctionne sous `LocalService` et reçoit la règle de pare-feu « Paxon NT Core » pour les
réseaux privés et les réseaux avec domaine.

::: warning
Sous macOS, un service de l’ordinateur n’a pas accès au microphone. Le [soundmodem](page:soundmodem) y exige **dès votre ouverture de
session, même sans fenêtre**. Sous Linux, le service accède à la carte son directement par ALSA ; si une session de bureau l’occupe,
choisissez là aussi le service pour votre compte.
:::

L’installation n’est possible qu’avec le fichier de paramètres standard, pas dans une fenêtre démarrée avec `--config` ni depuis une
AppImage.

## Question à la fermeture {#exit}

Si le core se termine avec la fenêtre et qu’une connexion est encore ouverte, Paxon pose la question à la fermeture :

- **Continuer en arrière-plan** maintient les connexions sans fenêtre.
- **Quitter** les enregistre pour le prochain démarrage.

**Ne plus demander** conserve la réponse durablement. Pour la poursuite en arrière-plan, cela correspond au deuxième mode.

## Arrêter le core {#stop}

**Arrêter Paxon complètement** sur la même page arrête le core et toutes les fenêtres ; celles d’autres ordinateurs perdent elles aussi
leur liaison. Un service installé redémarre à la prochaine ouverture de session ou au prochain démarrage de l’ordinateur.

## Dépannage {#trouble}

« votre compte utilisateur n’a pas le droit de travailler avec lui »
:   Le compte n’appartient pas au groupe du service, ou vous n’avez pas encore rouvert de session depuis qu’il y a été ajouté.

Le service ne démarre pas
:   La cause figure dans `paxon-core.log` dans le dossier de données, sous Linux aussi dans `journalctl -u paxon-core`, sous macOS dans le
    journal du système, sous Windows dans l’Observateur d’événements sous la source `PaxonCore`. Les liaisons rejetées y figurent
    également.

Le port série n’est pas accessible au service
:   Sous Linux, le compte `paxon` doit appartenir au groupe du périphérique, le plus souvent `dialout` : `sudo usermod -aG dialout paxon`,
    puis `sudo systemctl restart paxon-core`.
