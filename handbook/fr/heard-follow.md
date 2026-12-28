Paxon tient une liste de toutes les stations entendues et reconstitue, à partir des trames du canal, le texte des connexions d’autres
stations.

## Stations entendues {#heard}

`F12` affiche la liste sous le moniteur, la dernière station entendue en tête :

![La liste des stations entendues](scene:heard)

| Colonne | Signification |
|---|---|
| **Entendue** | heure, avec la date pour les entrées plus anciennes |
| **Canal** | canal radio |
| **Chemin** | **direct** ou les digipeaters traversés |
| **Trames** | nombre de trames reçues |
| **Signal** | niveau et qualité de la dernière trame, pour le soundmodem et AXUDP version 2 (dans ce cas, ceux du récepteur distant) |

Un double-clic ouvre **Connecter** avec l’indicatif, le chemin par digipeaters inversé et le canal radio. La connexion occupe le premier
canal libre.

**direct** signifie seulement que vous recevez la station sans digipeater ; le trajet inverse peut être moins bon.

## Suivre des connexions {#follow}

**Affichage › Suivre une connexion** assemble le texte des deux sens dans le bon ordre et élimine les répétitions :

![DL2ABC-7 lit dans la BBS DB0ABC](scene:follow)

La fenêtre montre d’abord la connexion la plus récente, y compris les trames déjà reçues ; les autres se choisissent sous **Connexion**.
Les trames non reçues sont signalées par « des trames manquent ici ».

Depuis le moniteur, **Suivre une connexion** dans le menu contextuel d’une trame ouvre la fenêtre pour la connexion de celle-ci.

::: tip
AX.25 transmet en clair. Toute station à portée peut suivre vos connexions de la même manière.
:::

## Ping {#ping}

::: since 4.0.4065
Le ping envoie à une station cinq trames TEST l’une après l’autre, sans connexion. La station distante renvoie chacune d’elles (AX.25 2.2) :

1. Choisissez **Outils › Ping**, ou **Ping** dans le menu contextuel d’une station de la liste des stations entendues.
2. Vérifiez **Station et chemin** (digipeaters après l’indicatif), **Mon indicatif** et **Canal**.
3. Cliquez sur **Démarrer**.

![Ping vers DB0ABC : une trame est restée sans réponse](scene:ping)

Le **Temps aller-retour** compte de la remise de la trame au périphérique jusqu’à la réponse ; il comprend donc l’attente du canal libre et
les deux émissions. Si rien n’arrive pendant 10 secondes après l’émission, 10 secondes de plus par digipeater, la trame est considérée comme
sans réponse et la suivante part.

Les stations antérieures à AX.25 2.2 ne connaissent souvent pas `TEST` et restent muettes. L’absence de réponse ne signifie donc pas que la
liaison est perturbée. Les TNC en mode hôte et PC/FlexNet ne sont pas proposés : c’est l’appareil qui y forme les trames.
:::
