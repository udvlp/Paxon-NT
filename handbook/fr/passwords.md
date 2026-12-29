Les BBS et les digipeaters authentifient les utilisateurs et les sysops par des méthodes de défi-réponse, pour que le mot de passe ne soit
jamais émis en clair. Paxon calcule la réponse à partir du mot de passe enregistré.

## Déroulement {#how}

Après une commande comme `priv` ou `sys`, la station distante envoie un défi, ici selon BayCom :

```
DB0ABC> 3 7 1 12 5
```

Elle demande les caractères aux positions 3, 7, 1, 12 et 5 du mot de passe. Paxon les envoie aussitôt, noyés dans une ligne de caractères
aléatoires.

## Enregistrer un mot de passe {#add}

1. Sous **Outils › Stations**, choisissez la station distante.
2. Sur la page **Mots de passe**, cliquez sur **Ajouter**.
3. Choisissez l’indicatif propre. Le SSID n’est pas pris en compte.
4. Choisissez **Type** et **Méthode**.
5. Saisissez le mot de passe ; majuscules, minuscules et espaces comptent.

![Un mot de passe pour DB0XYZ](scene:station-password)

**Type**
:   **Utilisateur** pour l’identification comme utilisateur, **Sysop** pour celle de l’exploitant. Si un seul type est enregistré, le mot
    de passe vaut pour les deux.

**Méthode**
:   Imposée par la station distante :

| Méthode | Défi |
|---|---|
| `BayCom` | cinq positions dans le mot de passe |
| `MD5` | chaîne de caractères entre crochets : `[1234567890]` ; la réponse est le hachage MD5 de la chaîne et du mot de passe |
| `DieBox` | date et heure de la dernière identification ; le mot de passe est une table de 1620 caractères |

::: since 4.0.4067
La méthode `Winlink` est l’identification en mode terminal auprès d’une passerelle RMS. Après `login`, la passerelle envoie trois positions
dans le mot de passe, chacune sous forme d’un chiffre :

```
Login [718]:
```

Paxon répond avec les caractères aux positions 7, 1 et 8 et trois caractères aléatoires, tous dans un ordre aléatoire. Saisissez le mot de
passe du compte Winlink pour chaque passerelle que vous utilisez ; le **Type** n’a pas d’importance.

La ligne `;PQ:` dans le message d’accueil de la passerelle s’adresse aux programmes de messagerie comme Winlink Express. Paxon n’y répond
pas.
:::

## Quand Paxon répond {#when}

Paxon ne répond que dans les 20 premières lignes après l’établissement de la connexion et dans les trois lignes qui suivent une commande
de votre part : `sys`, `sysop`, `priv`, `pw`, `password`, `passwd`, `login` ou `//sys`. Une station distante ne peut donc pas
demander des réponses à n’importe quel moment.

## Dépannage {#trouble}

Paxon ne répond pas
:   Le mot de passe doit être enregistré pour l’indicatif de la station distante indiqué dans la barre d’état et pour l’indicatif propre
    en cours d’utilisation.

La station distante refuse
:   Vérifiez la méthode et l’orthographe exacte du mot de passe.

::: warning
Les mots de passe sont enregistrés en clair dans la base de données des stations. Ne transmettez pas ce fichier. Dans une
[sauvegarde](page:backup), ils ne figurent qu’à votre demande, et chiffrés.
:::
