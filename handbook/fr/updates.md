Paxon peut rechercher les nouvelles versions sur GitHub et les installer. Les paramètres et les données sont conservés.

## Recherche automatique {#automatic}

Si vous avez donné votre accord au premier démarrage, Paxon interroge GitHub à chaque démarrage, puis toutes les heures. Le réglage
s’appelle **Chercher régulièrement une nouvelle version** et se trouve sous **Outils › Paramètres › Avancé**.

La demande va à `api.github.com`. GitHub apprend ainsi l’adresse IP, l’heure et la version du programme (`User-Agent: Paxon-NT/…`), rien
d’autre.

Une nouvelle version apparaît sous forme de bouton en surbrillance portant son numéro dans la barre de menus, à gauche de l’ordinateur. Un
clic dessus la télécharge, l’installe et redémarre Paxon. Il reprend ensuite les connexions ouvertes. Avec ZIP et `tar.gz`, le clic ouvre la
page de téléchargement.

## Recherche manuelle {#now}

La recherche manuelle interroge GitHub même si la recherche automatique est désactivée.

1. Choisissez **Info › Rechercher des mises à jour**.
2. Si une version est trouvée, confirmez l’installation avec **Oui**.
3. Paxon la télécharge, l’installe et redémarre. Il reprend ensuite les connexions ouvertes, comme après [Quitter](page:connecting#quit).

| Paquet | Installation |
|---|---|
| programme d’installation Windows | par Paxon ; Windows demande les droits d’administrateur |
| macOS, AppImage | par Paxon |
| paquets Linux | par Paxon, après saisie du mot de passe d’administrateur |
| ZIP, `tar.gz` | à la main ; Paxon ouvre la page de téléchargement |

## Vérification du téléchargement {#check}

Le paquet et `SHA256SUMS.txt` proviennent de la même version publiée sur GitHub. L’installation n’a lieu que si la somme de contrôle est
juste, et sous Windows seulement si la signature est valide et du même éditeur que le programme installé.

*Paquets Linux*
:   Le système demande le mot de passe par `pkexec`. Ensuite, `paxon-core` télécharge avec les droits root les paquets `paxon-core` et
    `paxon`, les vérifie et les installe avec le gestionnaire de paquets. Paxon demande confirmation avant de redémarrer.

*AppImage*
:   Si le fichier porte le nom de la version publiée (`Paxon-<version>-x86_64.AppImage`), le nouveau reçoit lui aussi son nom d’origine.
    Un fichier renommé garde son nom.

Si Paxon fonctionne en arrière-plan ou sans fenêtre, cette partie est elle aussi remplacée et redémarrée.

## Changements {#whats-new}

Tous les changements figurent dans le [journal des modifications](https://github.com/udvlp/Paxon-NT/blob/main/CHANGELOG.md) (en anglais).
**Info › À propos** affiche la version installée.

## Dépannage {#trouble}

« La recherche d’une nouvelle version a échoué »
:   Pas de liaison avec GitHub, par exemple faute d’accès à Internet ou à cause d’un pare-feu. Paxon répète la recherche.

« Paxon NT … ne peut pas être installé d’ici, car … »
:   Sous Linux, il manque `pkexec` ou, dans la session, un agent polkit qui demande le mot de passe. Installez les paquets à la main.

« Paxon NT … n’a pas pu être téléchargé »
:   Téléchargez le paquet à la main et [installez-le](page:install) par-dessus la version existante.
