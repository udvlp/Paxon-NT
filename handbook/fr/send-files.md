**Fichier › Envoyer** transmet des fichiers et des textes sur le canal sélectionné, avec l’un des protocoles binaires usuels ou en texte
simple.

## Déroulement {#steps}

1. Sélectionnez le canal connecté, puis **Fichier › Envoyer**.
2. Choisissez **Fichier(s)** à gauche et le protocole à droite, puis **Suivant**.
3. Composez la liste des fichiers avec **Ajouter**. En dessous figurent la taille et, si elle est connue, la durée estimée : d’après le
   dernier transfert sur cette connexion, sinon d’après le débit du canal radio (soundmodem, modems AATiS).
4. Cliquez sur **Terminer** ; les autres étapes sont facultatives.

![Le dialogue d’envoi avec le choix du protocole](scene:send)

Plusieurs fichiers sont transmis l’un après l’autre. La [barre d’état](page:receive-files#progress) indique la progression, la **File
d’attente** du même dialogue les fichiers en attente. **Arrêter** dans la barre d’outils met fin au transfert en cours.

Vous pouvez aussi faire glisser des fichiers du gestionnaire de fichiers vers la console, un canal de la barre ou le dialogue d’envoi.

## Protocoles {#protocol}

Les deux côtés doivent connaître le protocole :

| Protocole | Caractéristiques | Diffusion |
|---|---|---|
| **Didadit** | somme de contrôle par bloc, reprise après interruption | Paxon et d’autres terminaux récents |
| **YAPP** | sommes de contrôle (YappC) et reprise, si l’autre côté les prend en charge | BPQMail et de nombreux programmes hors d’Allemagne |
| **AutoBin** | somme de contrôle à la fin, pas de reprise | presque tous les terminaux allemands, DieBox, OpenBCM |
| **7Plus** | codage en texte avec correction d’erreurs pour les messages, voir [7Plus](page:seven-plus) | BBS |
| **GoText** | texte que le destinataire enregistre comme fichier | quelques terminaux |
| **Texte** | sans protocole | toute station distante |

## Réduire des images {#picture}

À 1200 bit/s, le débit utile dépasse à peine 100 octets/s dans le meilleur des cas ; une photo de 3 Mo demanderait plus de sept heures.
**Réduire l’image** convertit l’image choisie avant l’envoi. **Plus grand côté** et **Qualité** déterminent le résultat ; l’aperçu et la
durée du transfert suivent.

![Une photo est réduite avant l’envoi](scene:shrink-picture)

Le fichier d’origine reste inchangé. **Coller une image** reprend une image du presse-papiers.

## ZIP et découpage {#zip}

**Envoyer en ZIP si cela réduit la taille** compresse chaque fichier pour lequel cela en vaut la peine. La station distante doit le
décompresser.

À l’étape suivante, **Découper** divise les gros fichiers, par exemple en parties de 10 ko (format BinSplit). Après une interruption,
seules les parties manquantes sont alors à renvoyer. À la réception, Paxon assemble lui-même ces parties.

## Envoyer des textes {#text}

1. À la première étape, choisissez **Saisie de texte** au lieu de **Fichier(s)**.
2. Saisissez ou collez le texte.
3. Pour un message destiné à une BBS, indiquez à l’étape suivante la commande sous **Texte avant**, par exemple `s dl2abc Hello`, et le
   caractère de fin `^Z` sous **Texte après**.
4. Cliquez sur **Terminer**.

Les deux textes peuvent être enregistrés comme **Modèles**. `%n` y représente le nom du fichier, `%p` le numéro de la partie et `%q` le
nombre de parties.

À la dernière étape, les textes peuvent être [signés avec PGP](page:pgp#sign).

## Dépannage {#trouble}

Le transfert ne démarre pas
:   L’autre côté ne connaît pas le protocole ou a désactivé la réception automatique.

**Terminer** est grisé
:   Le canal n’est pas connecté, ou aucun fichier n’est choisi.
