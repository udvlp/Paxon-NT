Paxon utilise les canaux radio d’une installation PC/FlexNet (FlexNet32 de DK7WJ) sous Windows. La couche 2 fonctionne dans FlexNet ;
d’autres applications FlexNet peuvent travailler en parallèle.

Installer FlexNet pour Paxon n’a en général pas d’intérêt, car Paxon commande [directement](page:choose-device#have) la plupart des modems
et des TNC.

## Matériel adapté {#hardware}

Tout matériel pour lequel il existe un pilote FlexNet32. C’est utile pour les modems que Paxon ne prend pas en charge directement :

| Matériel | Pilote FlexNet |
|---|---|
| modem BayCom sur port série, 1200 bauds | `SER12` |
| modem BayCom sur port parallèle, 9600 bauds | `PAR96` |
| carte USCC et adaptateur EPP de BayCom | `USCC`, `EPP` |
| modem YAM | `YAM` |

Ces pilotes accèdent directement au matériel et ne fonctionnent généralement pas avec des adaptateurs USB. Il faut vérifier au cas par cas
s’ils marchent encore sous un Windows actuel.

## Prérequis {#needs}

- Windows ; ce type de périphérique n’existe pas sous Linux et macOS,
- FlexNet32 avec au moins un canal configuré. Il ne fait pas partie de Paxon.

## Configuration {#setup}

1. Vérifiez dans FlexNet que les canaux fonctionnent.
2. Choisissez **Outils › Paramètres › Périphériques**, cliquez sur **Ajouter** et choisissez `PC/FlexNet`.
3. Cliquez sur **OK**, puis sur **Appliquer**.
4. Confirmez la demande du contrôle de compte d’utilisateur pour `paxon-flexnet.exe`.

Le noyau FlexNet ne se charge qu’avec les droits d’administrateur. Seul le programme auxiliaire les reçoit, pas Paxon.

## Vérification {#check}

Les **Propriétés** indiquent la version de FlexNet et, sous **Canaux**, les canaux radio que propose aussi le dialogue **Connecter**.

Si FlexNet entretient ses propres liaisons avec des digipeaters, il se charge du routage vers les destinations éloignées. Choisissez pour
cela le canal sans numéro.

## Paramètres {#settings}

À l’exception du [nom](page:devices#name), tous les paramètres se règlent dans FlexNet. La page **AX.25** n’existe pas,
l’[inspecteur de liaison](page:ax25#inspector) n’affiche qu’une partie des valeurs.

## Dépannage {#trouble}

« DLL introuvable »
:   `flxapi32.dll` manque dans le dossier de FlexNet. Réinstallez FlexNet, ou faites pointer la variable d’environnement `flexnet` sur son
    dossier et redémarrez Paxon.

« FlexNet a besoin des droits d’administrateur ; la demande a été refusée »
:   Désactivez le périphérique sous **Périphériques**, cliquez sur **Appliquer**, réactivez-le et cliquez de nouveau sur **Appliquer**.

« Programme auxiliaire FlexNet introuvable »
:   `paxon-flexnet.exe` manque dans le dossier du programme. Réinstallez Paxon.

« FlexNet n’est disponible que sous Windows »
:   Utilisez l’un des [autres types de périphérique](page:choose-device#have).

La liste **Canaux** est vide
:   Aucun canal n’est configuré dans FlexNet.
