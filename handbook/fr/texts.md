Sous **Outils › Paramètres › Textes** se trouvent les textes que Paxon envoie automatiquement, en réponse à des commandes à distance ou
sur pression d’une touche.

## Vue d’ensemble {#which}

| Texte | Envoyé |
|---|---|
| **Accueil** | après l’établissement d’une connexion entrante |
| **Accueil (absent)** | à la place du précédent, tant que ni une fenêtre ni Paxon Remote n’est connecté à Paxon ; vide : **Accueil** |
| **Au revoir (//Q)** | à `//quit` |
| **Information sur la station (//I)** | à `//info` : on y indique d’ordinaire l’emplacement, le matériel et l’antenne |
| **Nouveautés (//NE)** | à `//news` |
| « Texte prédéfini 1 » à « Texte prédéfini 10 » | sur [pression d’une touche](page:reading-writing#macros) |

Les autres textes vides ne sont pas envoyés ; `//info` et `//news` reçoivent alors une indication en ce sens.

Le champ de saisie ne coupe les longues lignes qu’à l’affichage. Les fins de ligne et les lignes vides sont envoyées telles qu’elles ont été
saisies avec la touche Entrée.

## Variables {#placeholders}

`%n` représente le nom de la station distante tiré de la [base de données des stations](page:stations), à défaut son indicatif, `%%` un
signe pour cent.

## Textes par station {#per-station}

1. Sous **Outils › Stations**, choisissez la station et la page **Textes**.
2. Choisissez le texte et saisissez la version particulière.
3. **Envoyer le texte par défaut avant** détermine si le texte général précède ou s’il est remplacé.

## Accents et longueur {#style}

Sans autre réglage, les textes partent en Windows-1252. Les terminaux qui utilisent un autre jeu de caractères affichent mal les lettres
accentuées ; pour eux, les lettres sans accent sont le choix sûr.

Un écran de 2000 caractères occupe le canal environ 15 secondes à 1200 bit/s, sans compter les acquittements et les répétitions. Gardez
donc courts les textes envoyés automatiquement.
