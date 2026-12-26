7Plus code des fichiers binaires en texte, pour qu’ils puissent être déposés et transmis comme messages dans les BBS. Paxon contient le
codeur, le décodeur et la correction d’erreurs ; aucun programme externe n’est nécessaire.

## Recevoir {#receive}

Lisez les messages qui contiennent les parties dans un ordre quelconque, de préférence avec les [marques dans la
liste](page:mailbox#mark). Les parties portent les extensions `.p01`, `.p02`, et ainsi de suite, un fichier non découpé `.7pl`.

Paxon enregistre les parties dans le dossier de réception et indique celles qui manquent encore. À la dernière, il décode le fichier,
affiche « Fichier 7Plus décodé » et supprime les parties.

Les deux se désactivent sous **Outils › Paramètres › Fichiers** : **Assembler les parties automatiquement** et **Supprimer les parties
ensuite** (`decode_7plus` et `delete_7plus_parts` sous `[files]` dans `paxon.toml`).

## Correction d’erreurs {#damaged}

Chaque ligne porte une somme de contrôle. Paxon corrige lui-même les erreurs isolées. Si des lignes manquent ou ne peuvent pas être
corrigées, il écrit un *rapport d’erreurs* (`.err`) :

1. Envoyez le rapport d’erreurs comme message à l’expéditeur du fichier.
2. Il en tire un *fichier de correction* (`.cor`) avec les lignes manquantes.
3. Lisez le fichier de correction. Paxon complète les lignes et décode le fichier.

D’ici là, les parties doivent rester dans le dossier de réception. Le rapport d’erreurs et le fichier de correction correspondent à ceux
de 7PLUS 2.25.

## Envoyer {#send}

1. Sur le canal de la BBS, choisissez **Fichier › Envoyer** et le protocole **7Plus**.
2. Choisissez le fichier, 8 Mo au plus.
3. À l’étape suivante, indiquez la commande d’envoi sous **Texte avant**, par exemple `s pictures@dl %n (%p/%q)`, et le caractère de fin
   `^Z` sous **Texte après**. Chaque partie devient ainsi un message à part. Les deux figurent aussi sous **Modèles**.
4. Cliquez sur **Terminer**.

La syntaxe de la commande d’envoi dépend du logiciel de la BBS.

## Créer un fichier de correction {#correction}

Si vous recevez un rapport d’erreurs pour un fichier que vous avez envoyé, Paxon crée le fichier de correction et propose de l’envoyer. Il
faut pour cela que le fichier d’origine se trouve, inchangé, au même endroit.

::: tip
Pour une connexion directe entre deux terminaux, préférez Didadit : il transmet en binaire, donc avec moins de surcharge, et peut
reprendre des transferts.
:::
