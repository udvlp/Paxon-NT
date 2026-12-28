Le portable tient une liste des ordinateurs avec lesquels il travaille ; l’ordinateur radio, une liste des ordinateurs qu’il autorise.

## Liste des ordinateurs {#list}

**Gérer** à la fin de la liste dans la barre de menus ouvre le dialogue **Gérer les ordinateurs**.

![Le dialogue « Gérer les ordinateurs »](scene:manage-computers)

- **Nom court** change la désignation dans la barre de menus.
- **Monter** et **Descendre** fixent l’ordre.
- **Retirer** efface du portable l’entrée et sa clé. Sur l’ordinateur radio, l’accès subsiste jusqu’à ce qu’il y soit bloqué.
- **Changer l’accès** remplace l’adresse, la clé et le relais.

## Changer l’accès {#change}

Nécessaire après une nouvelle clé, une nouvelle adresse ou l’activation ultérieure du relais :

1. Choisissez l’ordinateur et cliquez sur **Changer l’accès**.
2. Collez la nouvelle ligne d’accès, ou modifiez les indications sous **À la main**.
3. Cliquez sur **OK**. Paxon teste la liaison ; si l’ordinateur radio n’est pas joignable, **Appliquer quand même** enregistre l’accès
   sans vérification.
4. Fermez **Gérer les ordinateurs** avec **OK**.

Si la modification concerne l’ordinateur en cours d’utilisation, elle prend effet au prochain démarrage de Paxon.

## Ordinateurs autorisés {#allowed}

Sur l’ordinateur radio, **Accessible depuis d’autres ordinateurs** montre sous **Ordinateurs autorisés** chaque accès accordé, avec la
date de la dernière connexion.

- **Bloquer** déconnecte aussitôt l’ordinateur et invalide sa clé, au relais aussi.
- **Autoriser un ordinateur** avec un nom existant crée une nouvelle clé ; l’ancienne perd sa validité.

Utilisez un nom propre à chaque ordinateur ; majuscules et minuscules sont équivalentes. Un appareil perdu peut ainsi être bloqué sans
renouveler les autres accès.

::: since 4.0.4061
**Accessible depuis d’autres ordinateurs** s’ouvre aussi depuis le portable pendant qu’il travaille avec l’ordinateur radio ; le titre
en indique le nom. L’adresse réseau, le relais, les serveurs KISS et AGWPE et les ordinateurs autorisés sont alors ceux de l’ordinateur radio.
Chaque ordinateur autorisé peut en autoriser d’autres et en bloquer. Après la perte d’un appareil, vérifiez donc que la liste ne contient
pas d’entrées inconnues.

Paxon demande confirmation avant que le portable ne se coupe lui-même l’accès :

- L’adresse réseau ou le relais par lequel il est connecté est modifié ou désactivé.
- Paxon sur l’ordinateur radio doit se terminer avec la dernière fenêtre ou immédiatement.
- Son propre accès est bloqué ou reçoit une nouvelle clé.

Pour autoriser et bloquer des ordinateurs depuis le portable, le core de l’ordinateur radio doit avoir au moins la version 4.0.4061. Les
services s’installent sur l’ordinateur radio lui-même.
:::

## Versions {#versions}

En se connectant, la fenêtre et le core échangent leurs versions. Des versions différentes travaillent ensemble tant que le protocole
concorde. Sinon, Paxon indique les deux versions et le côté à mettre à jour. La fenêtre ne propose les types de périphérique récents que
si le core les connaît ; une fenêtre plus ancienne ne les affiche pas.

| Core sur l’ordinateur radio | Marche à suivre |
|---|---|
| plus ancien que la fenêtre | Paxon propose de mettre à jour l’autre côté |
| plus récent que la fenêtre | [mettre à jour Paxon sur le portable](page:updates) |

## Mettre à jour l’autre côté {#update}

Si le core est plus ancien, un bouton en surbrillance portant « Core » et la version du portable apparaît dans la barre de menus, à gauche
de l’ordinateur. Un clic dessus met à jour l’autre côté. L’entrée « Mettre à jour … » de la liste des ordinateurs a le même effet.

L’ordinateur radio télécharge depuis GitHub la version qui fonctionne sur le portable, vérifie la somme de contrôle, l’installe et
redémarre. Il est injoignable pendant quelques minutes ; il reprend ensuite les connexions radio.

::: since 4.0.4066
Pendant l’installation de l’autre côté, le bouton est grisé.
:::

| Installation sur l’ordinateur radio | Mise à jour depuis le portable |
|---|---|
| paquets Linux, core comme service de l’ordinateur | oui |
| paquets Linux, autres modes | non ; gestionnaire de paquets de l’ordinateur radio |
| AppImage, macOS | oui |
| Windows, core comme service de l’ordinateur | oui |
| programme d’installation Windows, autres modes | seulement si une fenêtre est ouverte sur l’ordinateur radio |
| ZIP, `tar.gz` | non |

## Dépannage {#trouble}

« Paxon sur … ne peut pas se mettre à jour lui-même »
:   Le message en donne la raison, le plus souvent le type d’installation selon le tableau ci-dessus. Mettez l’ordinateur radio à jour à
    la main.

« … le service PaxonCoreUpdate manque »
:   Le service Windows provient d’une version plus ancienne. Sur l’ordinateur radio, exécutez comme administrateur
    `paxon-core --install-service --system`.

« … a déjà cette version ou une plus récente »
:   La mise à jour a déjà eu lieu. Paxon se reconnecte après le redémarrage du core.
