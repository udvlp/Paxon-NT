L’indicatif de l’expéditeur d’une trame AX.25 n’est pas authentifié. Une signature PGP prouve l’auteur et l’intégrité d’un texte ; le
texte lui-même reste en clair. Paxon ne propose pas de chiffrement, car celui-ci n’est pas autorisé dans le trafic radioamateur.

## Installer GnuPG {#prepare}

Paxon a besoin de GnuPG 2 :

- Linux : paquet `gnupg`, le plus souvent déjà installé.
- macOS : `brew install gnupg`.
- Windows : [Gpg4win](https://www.gpg4win.org/). Paxon cherche `gpg` dans `Program Files\GnuPG\bin`, puis, comme sur les autres systèmes,
  dans le chemin de recherche.

Une paire de clés se crée dans Kleopatra (Gpg4win) ou avec `gpg --quick-gen-key DL1ABC`. Les stations qui doivent vérifier vos signatures
ont besoin de la clé publique.

## Signer des textes {#sign}

1. Sous **Fichier › Envoyer**, choisissez le protocole **Texte**.
2. Allez à la dernière étape avec **Suivant**.
3. Activez **Signer** et choisissez la clé sous **Clé privée**.
4. Cliquez sur **Terminer**. GnuPG demande lui-même la phrase secrète.

## Vérifier des signatures {#check}

Paxon vérifie les textes signés à la réception et écrit le résultat dans la console :

« La signature est valide. »
:   Texte inchangé, la signature correspond à la clé.

« La signature n'est pas valide, le message a été modifié. »
:   Le texte a été falsifié ou modifié en route, par exemple par une conversion du jeu de caractères dans une BBS.

« Inconnu » avec un identifiant
:   La clé publique de l’expéditeur manque.

**Affichage simplifié des résultats après vérification des signatures** sous **Outils › Paramètres › Avancé** abrège la sortie.

## Clés publiques {#keys}

Sur la même page, **Ajouter automatiquement les clés publiques au trousseau** reprend les clés publiques reçues dans un trousseau séparé ;
par défaut, cette option est désactivée. Paxon n’accepte pas les clés secrètes.

::: warning
Une clé reçue par radio ne prouve pas encore l’identité. Comparez l’empreinte avec le titulaire par une autre voie.
:::
