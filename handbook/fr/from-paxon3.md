Paxon NT remplace Paxon 3 et peut être installé à côté de lui. Au premier démarrage sous Windows, il en reprend les paramètres et la base
de données des stations.

## Données reprises {#taken}

- indicatifs propres, canaux, affichage, couleurs et filtres du moniteur,
- périphériques avec leurs paramètres,
- dossiers, textes, télécommande et sons,
- base de données des stations avec noms, mots de passe et notes,
- positions des fenêtres et dernières stations appelées.

La reprise n’a lieu qu’une fois ; Paxon 3 reste inchangé. Les modifications qui y sont faites ensuite ne sont plus transmises. Les deux
programmes ne peuvent pas occuper le même port série en même temps.

## Passage à un autre ordinateur {#other-system}

1. Installez Paxon NT sur l’ancien ordinateur et lancez-le une fois pour qu’il reprenne les données de Paxon 3.
2. Avec **Fichier › Sauvegarde**, créez une sauvegarde qui contient les mots de passe.
3. Restaurez-la sur le nouvel ordinateur, voir [Sauvegarde et transfert](page:backup).

Vérifiez ensuite les ports série sous **Outils › Paramètres › Périphériques** : `COM3` devient par exemple `/dev/ttyUSB0` sous Linux.

Si Paxon NT ne fonctionne pas sur l’ancien ordinateur, exportez avec `regedit` la clé `HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon` sous
le nom `paxon3.reg` et importez-la sur le nouvel ordinateur avec `paxon --import-reg paxon3.reg`, sous Windows avec le chemin complet
`"C:\Program Files\Paxon\paxon.exe"`. Cet export ne contient pas la base de données des stations.

## Différences {#different}

| Paxon 3 | Paxon NT |
|---|---|
| Windows uniquement | Linux, macOS et Windows |
| carte son seulement avec un programme supplémentaire | [soundmodem](page:soundmodem) intégré avec FX.25 et IL2P |
| paramètres dans la base de registre | fichiers TOML, voir [Dossiers et fichiers](page:reference#files) |
| police matricielle en tailles fixes | police vectorielle de 75 à 300 %, police matricielle toujours disponible |
| Windows-1252 | en plus UTF-8, réglable pour chaque connexion |

S’y ajoutent la [liste des stations entendues](page:heard-follow), le suivi des connexions d’autres stations, [Balise et
APRS](page:beacon-aprs), l’[inspecteur de liaison](page:ax25#inspector), la réduction des images à l’[envoi](page:send-files) et YAPP.

::: tip
Pour retrouver la police matricielle de Paxon 3, décochez **Police moderne** sous **Outils › Paramètres › Affichage**.
:::
