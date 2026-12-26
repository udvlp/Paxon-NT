Paxon reconnaît le début d’un transfert à l’en-tête du protocole et enregistre le fichier dans le dossier de réception.

## Progression {#progress}

La barre d’état affiche une barre de progression, le nom et la taille du fichier :

![Un fichier arrive : 42 pour cent](scene:transfer#marks)

La barre (1) correspond au canal sélectionné ; les transferts sur d’autres canaux continuent indépendamment. À la fin, Paxon joue un son
et indique l’emplacement du fichier dans la console. **Arrêter** dans la barre d’outils met fin à la réception.

## Dossier de réception {#folder}

Le dossier se règle sous **Outils › Paramètres › Fichiers**, champ **Réception** ; par défaut, c’est le dossier des téléchargements. Les
fichiers existants ne sont pas écrasés ; un fichier de même nom s’appelle par exemple `Antenna (1).jpg`.

## Réception automatique {#automatic}

Paxon reconnaît Didadit, YAPP, AutoBin, 7Plus et GoText. La même page fixe quand la réception démarre :

| Réglage | Signification |
|---|---|
| **toujours** | pour chaque station |
| **pas pour BBS/digi** | seulement pour les terminaux, pas pour les BBS ni les digipeaters |
| **jamais** | la réception ne démarre pas |

Le type de station est déterminant : celui que Paxon reconnaît ou que vous fixez dans la [base de données des
stations](page:stations#general).

## Reprise après interruption {#resume}

Les fichiers incomplets de Didadit et de YAPP sont conservés 30 jours. Si le même fichier est renvoyé, le transfert reprend au point
d’interruption ; avec YAPP, l’autre côté doit le prendre en charge. AutoBin recommence toujours au début.

## Fichiers découpés {#parts}

Paxon assemble les fichiers découpés dès que toutes les parties sont là. Il en va de même pour 7Plus, [correction
d’erreurs](page:seven-plus#damaged) comprise.

## Dépannage {#trouble}

Des données binaires apparaissent dans la console
:   La réception n’a pas démarré. Vérifiez **Réception automatique** et le type de station, et faites renvoyer le fichier.

Le transfert piétine
:   Examinez la liaison dans le [moniteur](page:monitor) ou dans l’[inspecteur de liaison](page:ax25#inspector). Des `REJ` fréquents et
    des trames I répétées indiquent des erreurs de transmission ou des collisions.

::: warning
Les sommes de contrôle garantissent le transfert, pas le contenu. N’ouvrez que des programmes et des documents de source sûre.
:::
