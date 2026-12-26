Paxon reconnaît les listes de messages des systèmes de BBS courants. On y marque les messages à lire ou à supprimer ; Paxon envoie les
commandes correspondantes.

## Demander la liste {#list}

Les commandes de liste et de lecture dépendent du logiciel de la BBS :

| BBS | Liste | Lecture |
|---|---|---|
| DieBox, OpenBCM, BayBox | `list paxon` | `read paxon 12` |
| FBB, BPQMail | `l` | `r 1234` |

## Marquer des messages {#mark}

Les lignes de liste reconnues portent un point dans la marge. Un clic marque le message pour lecture, un autre annule la marque.

![Une liste dans la BBS : deux messages marqués pour lecture, un pour suppression](scene:mailbox-list)

Au clavier :

1. `F11` place le curseur sur la dernière ligne de la liste la plus récente.
2. `R` ou la barre d’espace marque pour lecture, `E` pour suppression ; la même touche annule la marque.
3. `Entrée` envoie les commandes pour tous les messages marqués.
4. `F11` revient à la fin.

`Ctrl` et `Flèche haut` ou `Flèche bas` passe à la liste précédente ou suivante. Le menu contextuel contient les mêmes fonctions :
**Marquer le message pour lecture**, **Marquer le message pour suppression** et **Envoyer les commandes**.

C’est la BBS qui décide si un message peut être supprimé, en général seulement pour vos propres messages.

## Enregistrer des messages {#save}

1. Démarrez l’enregistrement avec **Fichier › Enregistrer**.
2. Demandez le message.
3. Terminez l’enregistrement avec **Enregistrer**.

Paxon reconnaît lui-même les fichiers contenus dans les messages, comme les parties 7Plus, voir [Recevoir des
fichiers](page:receive-files) et [7Plus](page:seven-plus).

## Écrire des messages {#write}

La commande habituelle est `s` avec le destinataire ou la rubrique, puis la BBS demande le titre. Le texte se prépare dans la zone de
saisie avec `Ctrl` et `Entrée`, ou s’envoie par le [dialogue d’envoi](page:send-files#text) avec la commande et le caractère de fin.

## Identification par mot de passe {#login}

Paxon répond aux demandes de mot de passe selon BayCom, MD5 et DieBox, voir [Mots de passe](page:passwords).

::: tip
Si aucun point n’apparaît dans la marge, Paxon ne connaît pas le format de la liste. Pour qu’il soit ajouté, il suffit de le signaler par
le lien au bas de cette page, avec quelques lignes de la liste et le nom du logiciel de la BBS.
:::
