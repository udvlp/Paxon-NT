L’accès utilisateurs AXUDP accepte des stations de n’importe quelle adresse sans qu’elles soient saisies : pour un digipeater que les
utilisateurs joignent par Internet ou HAMNET. Une liaison vers une station distante fixe est en revanche un périphérique
[AXUDP](page:axudp).

## Stations distantes adaptées {#hardware}

Tout programme qui émet en AXUDP avec somme de contrôle (FCS) et reçoit les réponses sur le même port UDP, par exemple :

| Logiciel de la station distante | À y saisir |
|---|---|
| Paxon NT | un périphérique [AXUDP](page:axudp) avec l’adresse et le port UDP de l’accès, keepalive activé |

Jusqu’ici, l’accès n’a été essayé qu’avec Paxon NT.

## Conditions requises {#needs}

- une adresse fixe ou un nom DNS dynamique,
- dans le routeur, une redirection du port UDP local vers l’ordinateur, et une autorisation dans le pare-feu de celui-ci.

Les utilisateurs n’ont besoin ni de l’une ni de l’autre : les réponses vont à l’adresse et au port d’où est venue leur dernière trame, et
passent ainsi leur routeur.

## Configuration {#setup}

1. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `AXUDP accès utilisateurs`.
2. Le port local reste 10093, sauf accord différent.
3. Cliquez sur **OK**, puis sur **Appliquer**.
4. Communiquez aux utilisateurs l’adresse, le port UDP et l’indicatif du digipeater.

Un seul accès utilisateurs est possible par port UDP local. Les périphériques AXUDP à station distante fixe peuvent utiliser le même port :
ce qui vient d’une de leurs adresses va à leur périphérique, tout le reste à l’accès utilisateurs.

## Paramètres {#settings}

| Réglage | Signification |
|---|---|
| **Port UDP local** | port de réception, que les utilisateurs saisissent comme port de destination |
| **Transmettre aussi directement les trames entre ces stations** | les trames pour un indicatif connu vont en plus tout droit à sa station ; sans ce réglage, les utilisateurs n’entendent que le digipeater |

::: since 4.0.4074
Les stations peuvent aussi s’y identifier par indicatif et mot de passe : [Identification à l’accès utilisateurs AXUDP](page:paxnet-ports#login).
:::

## Attribution des indicatifs {#calls}

Pour chaque indicatif avec son SSID, Paxon retient l’adresse et le port de la dernière trame. C’est la station qui l’a émise qui compte : le
dernier digipeater dont le bit H est à 1, sinon l’expéditeur.

| Trame | Va à |
|---|---|
| pour un indicatif connu | sa dernière adresse |
| SSID inconnu | toutes les stations du même indicatif avec un autre SSID |
| trame UI pour un indicatif inconnu, une balise par exemple | toutes les stations ayant donné signe de vie dans les 15 dernières minutes |
| autre trame pour un indicatif inconnu | personne |

- Tout datagramme est un signe de vie, même un keepalive vide.
- Après 24 heures sans signe de vie, une station est oubliée. L’attribution survit à un redémarrage.
- Au plus 1000 stations sont conservées, 32 par adresse IP ; au-delà, les plus longtemps silencieuses disparaissent.
- Pendant une connexion, un indicatif ne change d’adresse que lorsque l’ancienne est restée silencieuse 60 secondes.

## Dépannage {#trouble}

**Prêt**, mais aucune station connue
:   Rien n’arrive : vérifiez la redirection de port, le pare-feu et les données saisies par les utilisateurs.

Une connexion vers un utilisateur reste sans réponse
:   Un utilisateur n’est connu qu’après une trame émise par lui, par exemple une connexion ou une balise. Sans keepalive, son routeur referme
    vite le chemin.

« un autre périphérique y est déjà l’accès utilisateurs »
:   Deux accès utilisateurs ont le même port UDP local.

::: warning
AXUDP ne connaît pas d’authentification. Sans identification, chacun à l’accès utilisateurs peut émettre sous n’importe quel indicatif et recevoir ses trames.
N’y accordez pas de droits d’après le seul indicatif.
:::
