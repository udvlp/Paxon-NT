Cette page décrit l’exploitation à distance dans le réseau local. Les périphériques et les connexions fonctionnent sur
l’*ordinateur radio* ; on les pilote depuis un second ordinateur, ici le *portable*. Paxon est installé sur les deux, si possible dans la
même version.

## Préparer l’ordinateur radio {#radio-computer}

1. Cliquez à droite dans la barre de menus sur le nom de l’ordinateur et choisissez **Accessible depuis d’autres ordinateurs**.
2. Sur la page **Accès**, choisissez **Dans le réseau local** et cliquez sur **Appliquer**.
3. Notez l’adresse affichée en dessous, `192.0.2.34` sur l’image. Une autre adresse ou un autre port que 7040 se règle sous **Plus**.

![Le dialogue « Accessible depuis d’autres ordinateurs » avec un portable autorisé](scene:remote-access)

Chaque ordinateur qui accède a besoin de sa propre clé :

4. Cliquez sur **Autoriser un ordinateur**.
5. Donnez un nom, par exemple `laptop`, et cliquez sur **Autoriser**.
6. Transférez la *ligne d’accès* affichée sur le portable avec **Copier**.

![La ligne d’accès pour le portable, en code QR et en texte](scene:allow-computer)

::: warning
La ligne d’accès contient la clé. Quiconque la possède et atteint le réseau peut émettre sous votre indicatif. Transférez-la par une voie
sûre et effacez ensuite les copies.
:::

## Préparer le portable {#laptop}

1. Cliquez à droite dans la barre de menus sur le nom de l’ordinateur et choisissez **Ajouter un autre ordinateur**.
2. Collez la ligne sous **Ligne d’accès** ; si elle est dans le presse-papiers, Paxon la reprend lui-même. Le champ est vidé une fois la
   ligne lue.
3. Cliquez sur **À la main** et indiquez sous **Adresse** celle de l’ordinateur radio : `192.0.2.34`. Sans relais, elle ne figure pas dans
   la ligne d’accès.
4. **Nom court** fixe la désignation dans la barre de menus, par exemple `funkpc` ; s’il est vide, le nom de l’autre ordinateur
   s’applique.
5. Cliquez sur **OK**.

![Le dialogue « Ajouter un autre ordinateur » avec l’adresse de l’ordinateur radio](scene:add-computer)

Paxon teste la liaison. Si elle échoue, le dialogue en donne la raison et ajoute tout de même l’ordinateur si vous le souhaitez.

Paxon passe à l’ordinateur radio. La barre de menus affiche `funkpc` avec un globe, les consoles montrent l’historique de là-bas. Au
prochain démarrage, le portable rétablit lui-même la liaison.

## Passer d’un ordinateur à l’autre {#switch}

Un clic sur le nom de l’ordinateur ouvre la liste ; la première entrée est votre propre ordinateur. Les connexions radio établies sont
conservées lors du changement.

Paxon doit fonctionner sur l’ordinateur radio ; pour l’exploitation sans fenêtre ouverte, voir [Fonctionnement sans
fenêtre](page:without-window). Les fichiers, l’usage de plusieurs fenêtres et les coupures de liaison sont traités sous [Travailler sur
l’autre ordinateur](page:working-remotely).

## Bloquer un accès {#block}

Sur l’ordinateur radio, choisissez l’entrée sous **Ordinateurs autorisés** et cliquez sur **Bloquer**. La liaison est coupée aussitôt et
la clé perd sa validité. En cas de perte d’un ordinateur, faites-le sans tarder.

## Dépannage {#trouble}

« L’autre ordinateur est injoignable »
:   Vérifiez que Paxon fonctionne sur l’ordinateur radio et que l’adresse est juste. Son pare-feu doit autoriser le port TCP 7040 depuis
    le réseau local, sous Linux avec ufw par `sudo ufw allow 7040/tcp`, sous Windows par l’autorisation dans les réseaux privés.

« L’autre ordinateur ne connaît pas cette clé »
:   L’accès est bloqué ou a été accordé de nouveau sous le même nom. Autorisez une nouvelle fois l’ordinateur et utilisez la nouvelle
    ligne d’accès.

Après quelque temps, la liaison ne s’établit plus
:   L’ordinateur radio a reçu une autre adresse par DHCP. Configurez une attribution fixe dans le routeur.

**OK** est grisé
:   Le texte au-dessus indique ce qui manque.
