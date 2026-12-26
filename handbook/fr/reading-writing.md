Fonctions de la console et de la zone de saisie, enregistrement, textes prédéfinis et jeux de caractères.

## Envoi {#input}

`Entrée` envoie la ligne où se trouve le curseur. Les lignes envoyées restent dans la zone de saisie et peuvent être renvoyées.

- `Ctrl` et `Entrée` : nouvelle ligne, sans envoyer.
- `Ctrl`, `Maj` et `Entrée` : envoyer la ligne sans CR final.
- `^` et une lettre : caractère de contrôle, par exemple `^Z` (0x1A) pour terminer un message dans de nombreuses BBS.

Les lignes collées depuis le presse-papiers ne partent qu’avec `Entrée`.

## Remonter dans le texte {#scroll}

La molette, la barre de défilement et `Page préc.` font défiler la console. Un nouveau texte ne déplace pas la vue pendant ce temps. `F11`
va à la fin et dans la zone de saisie ; `Tab` ainsi que `Maj` et `Tab` passent d’une zone à l’autre.

![Console, zone de saisie et moniteur](scene:main-connected)

## Rechercher et copier {#find}

**Édition › Rechercher** (`Ctrl` et `F`) parcourt la zone active, `Ctrl` et `G` passe à l’occurrence suivante. `Ctrl` et `C` copie le
texte sélectionné. **Édition › Effacer la fenêtre de sortie** vide la console du canal après confirmation.

## Enregistrement dans un fichier {#save}

À partir de ce moment, **Fichier › Enregistrer** écrit tout le texte du canal dans un fichier, jusqu’à ce que **Enregistrer** soit choisi
à nouveau. La barre d’état affiche le nom du fichier. Le texte peut être ajouté à un fichier existant.

Si du texte est sélectionné, la commande n’enregistre que la sélection.

## Textes prédéfinis {#macros}

Dix textes peuvent être affectés à des touches, sous **Outils › Paramètres › Textes** à partir de « Texte prédéfini 1 (Ctrl+1) ».

1. `Ctrl` et `1` à `9` envoie le texte immédiatement.
2. `Ctrl`, `Maj` et `1` à `0` l’insère dans la zone de saisie.

Le dixième texte n’est accessible que de la seconde manière, car `Ctrl` et `0` rétablit la taille de la police.

## Écho local {#echo}

Paxon affiche lui-même le texte émis. Si la station distante renvoie un écho, désactivez **Connexion › Écho local** pour ce canal.

## Horodatage {#timestamp}

**Horodatage** sous **Outils › Paramètres › Général** place l’heure de réception devant le texte. Indépendamment de ce réglage,
l’info-bulle au bord gauche de la ligne l’indique.

## Jeu de caractères {#charset}

À la réception, Paxon reconnaît lui-même le codage. Pour l’émission, **Connexion › Jeu de caractères** s’applique, connexion par
connexion :

| Choix | Usage |
|---|---|
| **Latin-1** | valeur par défaut ; BBS et terminaux anciens (Windows-1252) |
| **UTF-8** | logiciels actuels |
| **Automatique** | UTF-8, dès que la station distante l’utilise |

## Taille de la police {#zoom}

`Ctrl` et `+` ou `-` change la taille de la police dans la console, la zone de saisie et le moniteur, `Ctrl` et `0` la rétablit. La police
et les couleurs se règlent sous [Affichage et sons](page:look-sound).
