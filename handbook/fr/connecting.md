Plusieurs connexions, chemins par digipeaters, choix du canal radio et du SSID, comportement à la fermeture.

## Canaux {#channels}

Chaque connexion occupe un *canal* de la barre située sous la zone de saisie. `F1` à `F10` sélectionnent les canaux 1 à 10, avec `Maj` 11
à 20, avec `Ctrl` 21 à 30.

Une feuille jaune signale du texte non lu. Le texte d’un canal est conservé après la déconnexion.

Il y a huit canaux par défaut, 40 au plus : **Outils › Paramètres › Général**, champ **Canaux**. **Lignes** fixe la quantité de texte
conservée par canal.

## Station et chemin {#path}

Dans le dialogue **Connecter**, on indique sous **Station** d’abord la destination, puis le chemin par les digipeaters :

| Saisie | Signification |
|---|---|
| `DB0XYZ` | direct |
| `DB0ABC DB0XYZ` | `DB0ABC` via `DB0XYZ` |
| `DL2ABC-7 DB0XYZ DB0ABC` | via `DB0XYZ`, puis `DB0ABC` |

Les digipeaters figurent dans l’ordre où la trame les traverse. Huit au plus sont admis ; `via` peut être placé entre les deux.

![Un chemin par un digipeater et un autre à travers le réseau des digipeaters](drawing:path)

Quand les digipeaters du chemin ne font que répéter, l’acquittement se fait de bout en bout : si une trame se perd sur un tronçon,
l’expéditeur la répète sur tout le chemin. Les digipeaters avec fonction de réseau (FlexNet, NET/ROM, (X)NET, BPQ) sécurisent chaque
tronçon séparément. Connectez-vous alors au digipeater le plus proche et poursuivez avec `c DB0ABC`.

La liste du champ contient les dernières stations appelées avec leur canal radio.

## Canal radio {#ports}

Sous **Canaux**, le dialogue énumère tous les [périphériques](page:devices) prêts. Dans ce manuel, ils s’appellent *canaux radio*, pour
les distinguer des canaux de la barre. Au clavier, `F1` à `F12` les sélectionnent.

![Le dialogue « Connecter »](scene:connect)

## Indicatif propre et SSID {#my-call}

**Mon indicatif** contient tous les indicatifs avec leurs SSID autorisés. Les connexions avec la même station distante sur le même canal
radio ne se distinguent que par l’indicatif propre ; Paxon propose donc un SSID libre.

## Déconnexion {#disconnect}

**Connexion › Déconnecter** émet `DISC` et attend la confirmation (**Déconnexion...**). Un second **Déconnecter** libère le canal
immédiatement.

Si la station distante ne répond plus, Paxon indique « Liaison coupée » une fois les essais épuisés et libère le canal. Le nombre d’essais
et la durée minimale figurent sous [Paramètres AX.25](page:ax25#page).

## Quitter avec des connexions ouvertes {#quit}

**Continuer en arrière-plan**
:   La fenêtre se ferme, les connexions restent établies. À la prochaine ouverture, le texte reçu entre-temps figure aussi dans les
    consoles.

**Quitter**
:   Le programme se termine et enregistre l’état des connexions. Au prochain démarrage, il les poursuit, si la station distante ne les a
    pas encore abandonnées.

## Ligne de commande {#keys}

`Échap` ouvre une ligne de commande : `c DB0XYZ` établit une connexion, `d` la coupe. Toutes les touches figurent sous [Touches, fichiers,
ligne de commande](page:reference).
