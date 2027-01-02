La page **Canaux** sous **Outils › PaxNet** fixe où le nœud travaille et ce qui est permis sur chaque canal.

![Les canaux de PaxNet avec numéros de port et propriétés](scene:paxnet-channels)

## Numéros de port {#numbers}

Les utilisateurs, le sysop et les lignes des paramètres désignent un canal par son numéro, de 0 à 99. Par défaut, c’est sa position dans
la liste des périphériques, comptée à partir de 0. Si vous changez un **Numéro de port** dans le dialogue, Paxon adapte les lignes des
voisins, des chemins de recherche et de la liste de blocage.

Les numéros bas sont d’usage pour les canaux d’utilisateurs. Ils figurent dans `PARMS` et ont leur place dans le texte pour `INFO`. Le
[moniteur](page:monitor#line) affiche le même numéro.

::: since 4.0.4067
Un nombre placé après le nœud dans le chemin d’une trame UI désigne aussi le canal : avec le chemin `DB0XYZ 2`, elle sort sur le port 2.
PaxNet retire le nombre du chemin.
:::

## Propriétés {#properties}

La case dans la liste active PaxNet sur le canal. Pour le canal sélectionné :

| Réglage | Effet |
|---|---|
| **Ouvert aux utilisateurs** | désactivé : seulement les voisins et ce qui arrive par eux ; pour les canaux de liaison |
| **Réservé à PaxNet, pas à Paxon** | le terminal n’y accepte pas de connexions et ne propose pas ce canal pour se connecter |
| **Trouver lui-même les voisins FlexNet** | voir [FlexNet](page:paxnet-neighbours#flexnet) |
| **NET/ROM : émettre et accepter NODES** | voir [NET/ROM](page:paxnet-neighbours#netrom) |
| **Maître DAMA** | PaxNet interroge les utilisateurs du canal |

Sans **Réservé à PaxNet, pas à Paxon**, le terminal et le nœud se partagent le canal ; les indicatifs décident qui reçoit une connexion.

## TNC en mode hôte et PC/FlexNet {#access}

::: since 4.0.4066
Sur les canaux de ces périphériques, PaxNet offre seulement un accès : les stations s’y connectent au nœud et, depuis l’invite, les stations du
canal sont joignables. Les canaux figurent dans la liste dès que le périphérique fonctionne, sont désactivés et portent la propriété
**accès seul**.

| | Sur ces canaux |
|---|---|
| possible | connexions à l’invite, à des destinations et voisins sur d’autres canaux, à des stations du canal, stations entendues, balises |
| impossible | voisins, digipeating, `FIND`, `PING`, maître DAMA |

- Chaque indicatif de PaxNet occupe un canal du TNC en mode hôte, après ceux de Paxon. Ne réglez pas plus de SSID que le TNC n’a de canaux
  libres.
- Vers l’extérieur, PaxNet appelle avec l’indicatif de l’utilisateur et le SSID inversé : `DL1ABC-1` devient `DL1ABC-14`.
- Les connexions sur ces canaux se terminent au redémarrage du core.
- `PC/FlexNet` et PaxNet ont besoin d’indicatifs différents.
- Si le TNC sait travailler en [6PACK](page:sixpack) ou en [KISS](page:kiss), configurez-le plutôt ainsi : ces limites ne s’appliquent alors pas.

Cette fonction n’a pas encore été essayée avec un TNC ou `PC/FlexNet`.
:::

## Accès par Internet {#internet}

Les utilisateurs de n’importe quelle adresse joignent PaxNet par le périphérique [AXUDP accès utilisateurs](page:axudp-users) sans y être
saisis. Les indicatifs ne sont pas vérifiés sur ce canal. Ne l’utilisez donc pas pour des liaisons : les voisins ont leur propre
périphérique [AXUDP](page:axudp).

## Identification à l’accès utilisateurs AXUDP {#login}

::: since 4.0.4074
Dans les propriétés du périphérique [AXUDP accès utilisateurs](page:axudp-users), la page **Identification** permet d’exiger que les
stations s’identifient d’abord auprès de [PaxNet](page:paxnet-overview). Avant cela, l’accès n’accepte d’une station que des connexions à
PaxNet lui-même, et elle n’y a que l’invite : pas de connexion au-delà, pas de digipeating, pas de convers, pas de BBS.

1. Mettez le port en service dans PaxNet, voir [Propriétés](page:paxnet-ports#properties).
2. Activez **Les stations s’identifient auprès de PaxNet par LOGIN**.
3. Sous **Autorisés**, saisissez par ligne un indicatif sans SSID, suivi de son mot de passe d’au moins 20 caractères. Il vaut pour tous les
   SSID.
4. Transmettez à chaque utilisateur son mot de passe par une voie confidentielle, ni par radio ni par l’accès.

L’utilisateur se connecte à PaxNet, tape [`LOGIN`](page:paxnet-visitor#others) et répond à la demande de cinq positions de son mot de passe.

- L’identification vaut pour tous les SSID de l’indicatif à cette adresse, même après la déconnexion et pour d’autres connexions. Elle prend fin
  avec une autre adresse, après une heure sans signe de vie et quand vous retirez l’indicatif. Un keepalive la maintient.
- Après trois réponses fausses, l’indicatif est bloqué pendant 60 minutes.
- Aux stations non identifiées, l’accès n’envoie que ce qui leur est destiné, pas de balises.
- Le sysop aussi s’identifie ici d’abord par `LOGIN`, puis par `SYSOP`.
- Les nœuds voisins ne peuvent pas s’identifier. Il leur faut un périphérique [AXUDP](page:axudp) à adresse fixe.

AXUDP reste non chiffré : chaque identification révèle cinq caractères du mot de passe, et quiconque falsifie l’adresse d’un utilisateur
identifié peut émettre en son nom. Utilisez de longs mots de passe aléatoires et changez-les de temps en temps.
:::

## DAMA {#dama}

Comme maître DAMA, PaxNet interroge à tour de rôle les stations connectées, qui n’émettent que sur demande. Cela évite les collisions sur
les canaux où les utilisateurs ne s’entendent pas entre eux.

- Les stations qui ont des données sont interrogées plus souvent, les inactives seulement toutes les 10 secondes.
- Toutes les 30 secondes, le maître laisse une pause pour les nouvelles connexions.
- Un seul maître peut travailler sur un canal. Sur les canaux de liaison, DAMA reste désactivé.

L’utilisateur n’a pas à activer DAMA dans Paxon ; son terminal reconnaît le maître à ses trames.

::: more
Cette fonction a été éprouvée avec (X)NET comme esclave, pas encore avec un TNC sur un canal radio.
:::

## Plusieurs canaux sur un émetteur {#shared}

Si des canaux se partagent un émetteur ou une antenne, ils ne doivent pas émettre en même temps. Sous **Canaux d’un même émetteur, par
ligne**, chaque émetteur a une ligne avec les numéros de port et le débit radio :

```
1 2 9600
```

Les canaux émettent alors à tour de rôle. Paxon calcule le temps d’émission d’après la longueur et le débit ; sans indication, 1200 bit/s
s’appliquent. Les soundmodems d’un même transceiver s’accordent déjà d’eux-mêmes.

## Paramètres d’émission {#tx}

TXDELAY, persistance et slottime appartiennent au périphérique et se trouvent sous **Outils › Paramètres › Périphériques**. Le sysop peut
aussi changer le TXDELAY [par radio](page:paxnet-sysop#commands).
