Si vous n’utilisez Paxon que sur un seul ordinateur, cette partie ne vous concerne pas.

Paxon se compose de deux programmes : le *core* (`paxon-core`) gère les périphériques et les connexions, la *fenêtre* (`paxon`) les
affiche et reçoit la saisie. Sur un ordinateur unique, la fenêtre démarre elle-même le core. En exploitation à distance, le core
fonctionne sur l’*ordinateur radio*, la fenêtre sur un autre ordinateur, appelé *portable* dans cette partie.

![Le core sur l’ordinateur radio, la fenêtre sur le portable](drawing:remote)

## Répartition {#where}

| Fonction | Emplacement |
|---|---|
| périphériques, carte son et PTT du soundmodem | ordinateur radio |
| indicatifs, canaux, textes, balises, commandes à distance | ordinateur radio |
| connexions, texte des consoles, moniteur | ordinateur radio |
| base de données des stations, mots de passe, vérification des signatures PGP | ordinateur radio |
| dossier de réception et fichiers incomplets | ordinateur radio |
| serveurs KISS et AGWPE | ordinateur radio |
| affichage, langue de l’interface, positions des fenêtres | portable |
| sons et notifications | portable |
| zones de saisie, séparées pour chaque ordinateur radio | portable |
| clés PGP privées, signature | portable |
| enregistrement du moniteur pour Wireshark | portable |

Les dialogues sont les mêmes qu’en local. **Outils › Paramètres** modifie donc les paramètres de l’ordinateur radio, à l’exception de
l’affichage, des sons et des notifications.

## Chemins vers l’ordinateur radio {#ways}

| Situation | Page |
|---|---|
| les deux ordinateurs dans le même réseau, ou directement joignables par VPN ou HAMNET | [Dans le réseau local](page:lan) |
| ordinateur radio derrière un NAT, sans redirection de port | [Par le relais](page:relay) |
| ordinateur sans Paxon installé, avec un navigateur seulement | [La fenêtre dans le navigateur](page:browser) |
| ordinateur radio sans interface graphique | [Serveur et Raspberry Pi](page:server) |
| relais administré par vous-même | [Relais propre](page:own-relay) |

Réseau local et relais ne s’excluent pas : un accès avec adresse et relais utilise l’adresse si elle est joignable, sinon le relais.

## Prérequis {#needs}

- Paxon NT sur les deux ordinateurs, si possible dans la même version. En cas d’écart, voir [Versions](page:manage-access#versions).
- Le core fonctionne sur l’ordinateur radio, même si personne n’y a ouvert de session ou si aucune fenêtre n’y est ouverte.
  [Fonctionnement sans fenêtre](page:without-window) en fixe le mode.
- Une clé propre à chaque ordinateur qui accède.

Linux, macOS et Windows se combinent librement.

## Sécurité {#security}

Par défaut, le core n’est joignable que depuis son propre ordinateur. L’accès s’ouvre dans le dialogue **Accessible depuis d’autres
ordinateurs**.

- Chaque liaison est chiffrée de bout en bout avec la clé de l’ordinateur, dans le réseau local comme par le relais.
- Après cinq échecs, le core rejette l’adresse concernée pendant une minute.
- Une clé bloquée perd immédiatement sa validité.

::: warning
Une clé donne un accès complet : émettre sous votre indicatif, modifier tous les paramètres et lire tout fichier auquel le core a accès,
sauf les fichiers de clés. Il n’existe pas d’accès restreint.
:::
