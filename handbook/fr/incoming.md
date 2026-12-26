Paxon accepte les connexions adressées à tous les indicatifs propres. Cette page décrit le déroulement, le filtrage par indicatif et le
texte d’accueil.

## Déroulement {#what-happens}

Une connexion entrante occupe le premier canal libre. Paxon joue le son choisi, affiche une notification s’il est en arrière-plan et
envoie le texte d’accueil.

Si aucun canal n’est libre, Paxon en informe l’appelant et déconnecte. Les connexions sortantes ont elles aussi besoin d’un canal libre ;
le nombre de canaux se règle sous **Outils › Paramètres › Général**.

## Accepter, ignorer, rejeter {#firewall}

Sur la même page, **Connexions entrantes** dans la section **Pare-feu** fixe le comportement général :

![La page « Général » des paramètres](scene:incoming)

| Réglage | Comportement |
|---|---|
| **accepter** | la connexion est acceptée (valeur par défaut) |
| **ignorer** | aucune réponse ; l’appelant attend jusqu’à l’expiration de son délai |
| **rejeter** | réponse par `DM`, l’appelant reçoit « Occupé » |

Le filtrage porte uniquement sur l’indicatif, indépendamment du pare-feu du système d’exploitation.

## Exceptions pour certaines stations {#per-station}

Une entrée de la base de données des stations est prioritaire sur le réglage général.

1. Sous **Outils › Stations**, choisissez la station ou créez-la avec **Ajouter**.
2. Sur la page **Général**, activez l’option **Pare-feu**.
3. Choisissez le comportement en dessous.

Une entrée sans SSID vaut pour tous les SSID qui n’ont pas d’entrée propre. On peut ainsi rejeter en général et n’autoriser l’accès qu’à
certaines stations.

## Accueil {#greeting}

Le texte **Accueil** sous **Outils › Paramètres › Textes** est envoyé dès que la connexion est établie. `%n` représente le nom tiré de la
[base de données des stations](page:stations), à défaut l’indicatif.

```
Hello %n, this is Anna in Example Town, JO40. Ring me with //ring
```

**Accueil (absent)** est envoyé tant que Paxon fonctionne en arrière-plan et qu’aucune fenêtre, pas même sur un autre ordinateur, ni aucun
Paxon Remote n’est connecté. Si ce texte est vide, l’accueil normal vaut dans ce cas aussi.

## Télécommande {#remote}

Avec des commandes comme `//help` ou `//ring`, l’appelant peut obtenir des informations ou vous appeler devant l’ordinateur. Les commandes
autorisées figurent sous [Commandes à distance](page:remote-commands).

::: tip
Un son particulier pour une station donnée se règle sous **Outils › Stations**, page **Sons**.
:::
