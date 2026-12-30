Une sauvegarde réunit dans un seul fichier les paramètres, la base de données des stations, les sons et les clés PGP des stations. Elle
peut être restaurée sur tout système d’exploitation pris en charge.

## Créer une sauvegarde {#make}

![Le dialogue « Sauvegarde »](scene:backup)

1. Choisissez **Fichier › Sauvegarde**.
2. Fixez le contenu supplémentaire :
    - **Inclure les textes des canaux** : contenu des consoles.
    - **Inclure les mots de passe et clés, chiffrés** : exige un mot de passe pour la sauvegarde. Sans ce mot de passe, seules les données
      d’accès sont perdues, le reste demeure lisible.
3. Cliquez sur **Sauvegarder** et choisissez l’emplacement.

Sans la seconde option, la sauvegarde ne contient pas de mots de passe.

::: since 4.0.4069
Avec la BBS intégrée s’ajoute **Inclure les messages de la BBS**. Les messages d’autrui n’ont pas à tomber entre les mains de tiers.
:::

## Restaurer une sauvegarde {#restore}

1. Choisissez **Fichier › Sauvegarde** et cliquez sur **Restaurer**.
2. Choisissez le fichier. Paxon en affiche la date et le contenu.
3. Saisissez au besoin le mot de passe de la sauvegarde et cliquez sur **Ouvrir**.
4. Choisissez les éléments à reprendre et cliquez sur **Restaurer**.

Paxon coupe toutes les connexions et redémarre. L’état précédent est conservé avec ses mots de passe dans le dossier `Backups` à côté des
paramètres et se rétablit de la même manière.

Les clés par lesquelles d’autres ordinateurs accèdent à celui-ci se choisissent à part. Ne les reprenez que si l’ordinateur remplace celui
qui a été sauvegardé ; deux ordinateurs avec les mêmes clés se gênent mutuellement.

::: tip
Après le passage à un autre ordinateur, vérifiez les ports série et les cartes son sous **Outils › Paramètres › Périphériques** ; leurs
noms changent en général.
:::

## Paquet de diagnostic {#diagnosis}

Le **Paquet de diagnostic** du même dialogue contient les journaux, les versions, les noms et les tailles des fichiers de Paxon ainsi que
les paramètres sans mots de passe ni clés, mais avec les indicatifs et les adresses. Ne le transmettez que dans un but précis.

## Dossier de données {#folders}

| Système | Dossier |
|---|---|
| Linux | `~/.config/paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Windows | `%APPDATA%\Paxon` |

Quittez Paxon avant d’y modifier des fichiers à la main. Le contenu est décrit sous [Dossiers et fichiers](page:reference#files).
