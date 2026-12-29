En mode hôte WA8DED, la couche 2 fonctionne dans le TNC : il établit les connexions, acquitte et répète. Paxon n’échange avec lui que des
commandes et des données utiles.

## Mode hôte, 6PACK ou KISS {#or-kiss}

| | Mode hôte | [6PACK](page:sixpack), [KISS](page:kiss) |
|---|---|---|
| couche 2 | dans le TNC | dans Paxon |
| connexions simultanées | limitées par les canaux du TNC | limitées par les canaux de Paxon |
| paramètres AX.25, AX.25 2.2 | selon le firmware, par ses commandes | page [**AX.25**](page:ax25) du périphérique |
| [inspecteur de liaison](page:ax25#inspector) | limité | complet |

6PACK est préférable, sinon KISS. « The Firmware » connaît le mode hôte et KISS ; 6PACK exige un [firmware à part](page:sixpack#hardware).

## Matériel adapté {#hardware}

| Matériel | Remarque |
|---|---|
| TNC2, par exemple TNC2C et TNC2H | avec « The Firmware » ou un firmware WA8DED en EPROM |
| TNC3, par exemple TNC3S | mode hôte dans le firmware d’origine |
| DR-9400, DR-7x00, PTC-II (SCS) | type de périphérique distinct `SCS PACTOR/PR`, voir [PACTOR avec les modems SCS](page:pactor) |
| SCS Tracker et DSP TNC | port série par USB |

Ces indications reposent sur la documentation des fabricants ; tous les appareils n’ont pas été essayés avec Paxon NT.

Ne conviennent pas les TNC dont le mode hôte est propre au fabricant, comme les Kantronics KPC-3 et KAM ou l’AEA PK-232. Utilisez-les avec
[KISS](page:kiss).

## Prérequis {#needs}

- un TNC avec mode hôte WA8DED ; le firmware TAPR du TNC2 ne le prend pas en charge,
- un port série ou un adaptateur USB,
- le débit du port terminal du TNC, 9600 ou 38400 d’ordinaire.

## Configuration {#setup}

1. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `Hostmode`.
2. Choisissez [**Port**](page:devices#serial-ports) et **Débit** ; la valeur par défaut est de 38400 bauds.
3. Cliquez sur **OK**, puis sur **Appliquer**.

Paxon met le TNC en mode hôte et inscrit les indicatifs propres sur ses canaux. L’état passe de « Passage en mode hôte » à **Prêt**.

## Initialisation {#init}

**Initialisation** contient les commandes envoyées à l’ouverture, **Désinitialisation** celles de la fermeture ; une commande par ligne,
sans `Échap` au début. Exemples pour « The Firmware » :

| Ligne | Signification |
|---|---|
| `T 25` | TXDELAY 250 ms |
| `P 63` | persistance |
| `W 10` | slottime 100 ms |
| `O 4` | Maxframe 4 |

Paxon ignore les commandes qui commencent par `C`, `D`, `I`, `M`, `Q` et `Y`, car il gère lui-même les connexions, les indicatifs, le
moniteur et le nombre de canaux. Les réponses du TNC figurent dans le moniteur.

## Vérification {#check}

Le [moniteur](page:monitor) n’affiche que ce que le TNC signale en mode hôte. Selon le firmware, les trames dont la couche 3 n’est pas du
texte manquent.

## Dépannage {#trouble}

« Le TNC ne répond pas »
:   Vérifiez l’alimentation, le câble et le débit ; sur le TNC2, celui-ci se règle par des commutateurs DIP.

« Passage en mode hôte » reste affiché
:   Le firmware ne connaît pas le mode hôte, ou le TNC est encore en mode KISS. Éteignez-le puis rallumez-le, ou utilisez-le comme
    périphérique [KISS](page:kiss).

Des connexions entrantes sont rejetées bien que Paxon ait des canaux libres
:   Les canaux du TNC sont occupés ; les firmwares anciens n’en ont souvent que quatre.
