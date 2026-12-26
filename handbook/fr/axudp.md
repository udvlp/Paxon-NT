AXUDP transmet les trames AX.25 dans des datagrammes UDP par Internet ou HAMNET. Chaque périphérique constitue une liaison avec une
station distante, en général un digipeater.

## Stations distantes adaptées {#hardware}

| Logiciel de la station distante | Remarque |
|---|---|
| (X)NET | éprouvé avec 1.39 |
| LinBPQ et BPQ32 | éprouvés ; entrée chez l’exploitant avec `MAP` |
| FlexNet32 | éprouvé, avec le pilote AXUDP |
| `ax25ipd` sous Linux | |
| Paxon NT et Paxon 3 | liaison directe entre deux terminaux |

## Prérequis {#needs}

L’exploitant de la station distante doit inscrire la liaison de son côté. Il faut échanger :

| Indication de la station distante | Votre indication |
|---|---|
| adresse, par exemple `axudp.example.org` | indicatif avec SSID |
| port UDP, 10093 d’ordinaire | port UDP, s’il est demandé |
| | adresse fixe ou nom DNS dynamique, si demandé |

De nombreux digipeaters apprennent eux-mêmes l’adresse de l’expéditeur ; l’adresse propre est alors inutile.

## Configuration {#setup}

1. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `AXUDP`.
2. Sous **Station distante (adresse ou nom)**, indiquez l’adresse et le port.
3. Le port local reste 10093, sauf accord différent.
4. Comme nom, saisissez l’indicatif du digipeater ; il apparaît dans le dialogue **Connecter**.
5. Cliquez sur **OK**, puis sur **Appliquer**.

![Les propriétés d’un périphérique AXUDP](scene:axudp)

## Routeur et pare-feu {#router}

Paxon envoie toutes les 25 secondes un datagramme vide pour maintenir l’association NAT dans le routeur. Pour les connexions sortantes,
cela suffit en général.

![Deux ordinateurs derrière des routeurs, et l’endroit où va chaque adresse](drawing:axudp)

Si la station distante doit pouvoir vous joindre à tout moment, il faut rediriger dans le routeur le port UDP 10093 vers l’ordinateur et
l’autoriser dans le pare-feu de celui-ci.

## Plusieurs stations distantes {#several}

Chaque station distante a son propre périphérique. Tous peuvent utiliser le même port local ; l’attribution se fait d’après l’adresse de
l’expéditeur.

## Paramètres {#settings}

| Réglage | Signification |
|---|---|
| **Port UDP de la station distante** | port de destination |
| **Port UDP local** | port de réception, à inscrire chez la station distante comme port de destination ; en dessous de 1024 (93 par exemple), un [droit](page:ipkiss#rights) est nécessaire sous Linux |
| **Intervalle keepalive en secondes (0 = aucun)** | intervalle des datagrammes vides qui maintiennent l’association NAT |

## Dépannage {#trouble}

**Prêt**, mais pas de réponse
:   L’état indique seulement que le socket est ouvert. Si le moniteur n’affiche que des trames émises, l’entrée manque chez la station
    distante, ou l’adresse et le port y sont faux.

« Adresse … introuvable »
:   Le nom ne peut pas être résolu : vérifiez l’orthographe ou l’accès au réseau.

« Un autre périphérique a déjà la station distante … »
:   Deux périphériques ont la même station distante et le même port local.

« Datagrammes rejetés pour somme de contrôle (FCS) erronée »
:   Des données qui ne sont pas de l’AXUDP arrivent sur le port. Isolément, c’est sans gravité.

::: warning
AXUDP ne connaît pas d’authentification. Paxon n’accepte que les datagrammes provenant de l’adresse enregistrée, mais une adresse
d’expéditeur peut être falsifiée.
:::
