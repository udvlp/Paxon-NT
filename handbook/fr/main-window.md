La fenêtre principale pendant une connexion avec `DB0XYZ` :

![La fenêtre principale pendant une connexion avec DB0XYZ](scene:main-connected#marks)

1. *Barre de menus*
2. *Ordinateur et périphériques* : l’ordinateur sur lequel Paxon travaille, à côté l’icône d’antenne avec l’état des périphériques
3. *Barre d’outils*
4. *Console* du canal sélectionné
5. *Zone de saisie*
6. *Barre des canaux*
7. *Moniteur* : trames émises et reçues de tous les canaux radio
8. *Barre d’état* : état de la connexion sélectionnée

La répartition entre console, zone de saisie et moniteur se modifie à la souris.

## Console {#console}

Chaque canal a sa propre console.

| Couleur | Signification |
|---|---|
| Bleu | texte reçu |
| Rouge | texte émis |
| Noir | messages d’état comme « Connecté à DB0XYZ » |

Un point vert dans la marge indique le début d’une connexion. `Ctrl` et `+` ou `-` changent la taille de la police, `Ctrl` et `0` la
rétablit.

## Zone de saisie {#input}

`Entrée` envoie la ligne où se trouve le curseur. Les lignes envoyées restent en place et peuvent être renvoyées avec `Entrée`. `Ctrl` et
`Entrée` insère une ligne sans envoyer.

## Barre des canaux {#channels}

Chaque canal reçoit une connexion. On change de canal à la souris ou avec `F1` à `F10`. L’icône indique l’état :

- feuille grise : libre,
- feuille blanche : connecté, pas de texte non lu,
- feuille jaune : texte non lu.

Le nombre de canaux se règle sous **Outils › Paramètres › Général**.

## Moniteur {#monitor}

Le moniteur affiche les trames émises en rouge, les trames reçues en bleu et leur contenu en vert :

```
[000: DB0XYZ > DL1ABC I23+]
```

Ici, `DB0XYZ` envoie à `DL1ABC`, sur le premier canal radio, une trame I avec N(R) = 2, N(S) = 3 et le bit poll à un. La notation complète
figure sous [Moniteur](page:monitor#line).

`F12` ou **Moniteur** dans la barre des canaux l’affiche en pleine taille, avec les stations entendues.

## Barre d’état {#status}

De gauche à droite :

| Champ | Signification |
|---|---|
| **Connecté** | état du canal, sinon **Déconnecté**, **Connexion...** ou **Déconnexion...** |
| vide | transfert ou enregistrement en cours |
| `DL1ABC` | indicatif propre sur ce canal |
| `DB0XYZ` | station distante |
| **Digi** | type de station reconnu |
| `T0` | essais consécutifs sans réponse (tries) |
| `U0` | trames non encore acquittées |
| `F3` | T1 (FRACK) en secondes |
| `M7` | Maxframe |
| vide | états comme `busy`, `rbusy`, `reject` ou `polling` |

Si `T` augmente sans que `U` diminue, les acquittements de la station distante n’arrivent pas. L’[inspecteur de
liaison](page:ax25#inspector) montre l’évolution dans le temps.

## Ordinateur et périphériques {#computer}

Le nom à droite dans la barre de menus est l’ordinateur sur lequel Paxon travaille ; « local » désigne le vôtre. L’icône d’antenne porte
un point vert quand tous les périphériques sont prêts, sinon un point rouge. Un clic ouvre la liste des périphériques.

::: more
Pilotage depuis un autre ordinateur : [Répartition sur deux ordinateurs](page:remote-overview).
:::
