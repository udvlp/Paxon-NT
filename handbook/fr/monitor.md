Le moniteur affiche toutes les trames AX.25 émises et reçues sur les canaux radio. Il défile au bas de la fenêtre ; `F12` ou **Moniteur**
dans la barre des canaux l’affiche en pleine taille.

![Le moniteur, et dessous les stations entendues](scene:monitor)

## Structure d’une ligne {#line}

```
[000: DL2ABC-7 > DB0ABC v DB0XYZ* I21^]
list paxon
```

| Partie | Signification |
|---|---|
| `000` | canal radio : `0` est le numéro du [périphérique](page:devices#order), `00` le port de celui-ci |
| `DL2ABC-7 > DB0ABC` | source et destination |
| `v DB0XYZ*` | chemin par les digipeaters ; `*` marque ceux qui ont déjà répété la trame (bit H) |
| `I21` | type de trame avec N(R) et N(S), ici N(R) = 2 et N(S) = 1 ; pour `RR`, `RNR`, `REJ` et `SREJ` seulement N(R) |
| `^` | Command/Response et Poll/Final, voir ci-dessous |

| Signe | C/R | P/F |
|---|---|---|
| `^` | Command | 0 |
| `+` | Command | 1 (Poll) |
| `v` | Response | 0 |
| `-` | Response | 1 (Final) |

Le contenu figure en vert sous l’en-tête. Les trames reçues sont en bleu, les trames émises en rouge.

## Types de trames {#types}

| Type | Fonction |
|---|---|
| `SABM`, `SABME` | établissement de la connexion en modulo 8 (AX.25 2.0) ou modulo 128 (AX.25 2.2) |
| `UA` | confirmation de `SABM`, `SABME` et `DISC` |
| `DM` | refus de la connexion, ou aucune connexion n’existe |
| `DISC` | déconnexion |
| `I` | trame d’information, numérotée et à acquitter |
| `RR` | prêt à recevoir, acquitte toutes les trames jusqu’à N(R) - 1 |
| `RNR` | comme `RR`, mais pas prêt à recevoir |
| `REJ` | redemande toutes les trames à partir de N(R) |
| `SREJ` | ne redemande que la trame N(R) (AX.25 2.2) |
| `FRMR` | erreur de protocole |
| `XID`, `TEST` | négociation de paramètres, test de la liaison |
| `UI` | datagramme sans connexion ni acquittement : balises, APRS |

Des `REJ` fréquents et des trames I émises plusieurs fois avec le même N(S) indiquent des erreurs de transmission ou des collisions. Si un
`SABM` reste sans réponse, la station distante ne vous reçoit pas, ou vous ne recevez pas sa réponse.

Les trames dont la couche 3 n’est pas du texte sont identifiées à la fin, par exemple par `NET/ROM`, `FLEXNET` ou `IP`. Paxon affiche en
clair ce que les nœuds NET/ROM et FlexNet s’annoncent, et décode les [trames APRS](page:beacon-aprs#others).

## Filtres {#filter}

Sous **Outils › Paramètres › Moniteur**, on masque des types de trames et des contenus, par exemple avec **État** toutes les trames sans
données utiles. L’exemple à côté en montre l’effet.

**Indicatifs seulement**
:   Trames provenant de ces indicatifs ou destinées à ceux-ci, séparés par des espaces. `DG1*` représente tous les indicatifs qui
    commencent ainsi ; sans SSID, tous les SSID sont compris.

**Canal**
:   Trames d’un canal radio. **Tous les canaux** lève la restriction.

Un filtre actif est indiqué dans la barre d’état du moniteur.

## Enregistrement {#record}

**Fichier › Enregistrer le moniteur** écrit toutes les trames, sans filtre et horodatées, dans un fichier (pcapng) pour
[Wireshark](https://www.wireshark.org/). La même commande arrête l’enregistrement.

**Fichier › Enregistrer** conserve le texte affiché quand le moniteur est sélectionné.

::: warning
Les enregistrements contiennent aussi le trafic d’autres stations. Ne les transmettez que dans un but précis, par exemple à un sysop pour
rechercher une panne.
:::
