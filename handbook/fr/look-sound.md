La police, les couleurs, les sons et les notifications concernent la fenêtre et sont indépendants des périphériques et des connexions.

## Police et couleurs {#display}

**Outils › Paramètres › Affichage** :

![La page « Affichage » des paramètres](scene:display)

**Taille de la police**
:   75 à 300 pour cent pour la console, la zone de saisie et le moniteur, aussi avec `Ctrl` et `+` ou `-`.

**Police moderne**
:   Police vectorielle ; sans coche, la police matricielle de Paxon 3.

**Apparence**
:   **Clair**, **Sombre** ou **Comme le système**.

Les couleurs se règlent séparément pour **Sortie**, **Saisie** et **Moniteur** ; **Prévisualisation** en montre un aperçu. **Par défaut**
rétablit les valeurs d’origine.

## Barre d’outils {#toolbar}

**Affichage › Barre d’outils** fixe la présentation des boutons : **Texte à droite**, **Texte dessous** ou **Icônes seulement**.

## Sons {#sounds}

**Outils › Paramètres › Sons** :

![La page « Sons » des paramètres](scene:sounds)

1. Sous **Événement**, choisissez l’occasion, par exemple « Connexion : établie (entrante) ».
2. Choisissez le **Son** : **Aucun**, **Haut-parleur PC** ou **Fichier son**.

L’ensemble des sons forme un **Schéma**, qui se conserve et s’échange avec **Enregistrer** et **Charger**. Les sons particuliers à une
station figurent dans la [base de données des stations](page:stations#own).

## Notifications {#notifications}

Sur la même page, **Si Paxon est en arrière-plan** active pour chaque événement une notification du système d’exploitation : connexions,
déconnexions, coupures de liaison, `//ring`, texte reçu et transferts de fichiers. Par défaut, elle est active pour les connexions
entrantes et pour `//ring`. Un clic dessus affiche le canal.

Sous Linux, un démon de notification est nécessaire sur le bureau ; macOS demande une fois si Paxon peut afficher des notifications.

Aucune notification n’apparaît
:   Vérifiez dans les réglages du système l’autorisation de Paxon et le mode « Ne pas déranger ».

## Lecteurs d’écran {#screen-reader}

::: since 4.0.4070
La fenêtre et tous les dialogues peuvent être lus et utilisés avec un lecteur d’écran : par AT-SPI sous Linux, avec VoiceOver sous
macOS, par UI Automation sous Windows, par exemple avec NVDA ou le Narrateur. Tant que Paxon est au premier plan, le nouveau texte du
canal affiché est lu, mais pas le moniteur. Il n’y a rien à activer dans Paxon. Cela ne fonctionne pas dans le navigateur.
:::
