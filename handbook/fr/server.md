Sur un ordinateur sans interface graphique, le core suffit. Il se pilote avec la fenêtre d’un autre ordinateur. Cette page décrit
l’installation sous Linux, par exemple sur un Raspberry Pi près du transceiver.

## Prérequis {#needs}

- Linux avec systemd, 64 bits (`amd64`, `arm64`) ou 32 bits (`i386`, `armhf`).
- Debian à partir de 12 (`armhf` à partir de 13), Raspberry Pi OS à partir de « bookworm » (32 bits à partir de « trixie »),
  Ubuntu à partir de 22.04 ou une autre distribution avec glibc à partir de 2.35.
- Accès par SSH ou console avec droits d’administrateur.
- Paxon avec fenêtre sur un second ordinateur.

## Installer le paquet {#install}

Téléchargez le paquet `paxon-core` depuis la [page des versions](https://github.com/udvlp/Paxon-NT/releases/latest).
`dpkg --print-architecture` indique l’architecture ; Raspberry Pi OS 64 bits est `arm64`.

| Système | Commande |
|---|---|
| Debian, Ubuntu, Raspberry Pi OS | `sudo apt install ./paxon-core_<version>_arm64.deb` |
| Fedora | `sudo dnf install ./paxon-core-<version>-1.x86_64.rpm` |
| Arch Linux, Manjaro | `sudo pacman -U paxon-core-<version>-1-x86_64.pkg.tar.zst` |

Le paquet crée le compte `paxon` et le dossier de données `/var/lib/paxon`. Le service n’est pas encore activé.

## Activer le service {#service}

::: since 4.0.4060
La voie courte demande l’accès pour d’autres ordinateurs et active le service :

```
sudo paxon-core --setup-core
```

À la question sur l’accès, répondez `l` pour le réseau local, `r` pour le relais ou `b` pour les deux. À la fin s’affichent la clé, la ligne
d’accès, le code QR et l’adresse pour le portable ; poursuivez-y avec [Ajouter un autre ordinateur](page:lan#laptop). Si un pare-feu est actif,
ouvrez le port indiqué, voir [Accès depuis le réseau local](page:server#network). Un nouvel appel modifie l’accès. Les périphériques et PaxNet restent
inchangés.

Les étapes une à une, à la main :
:::

```
sudo paxon-core --install-service --system
sudo paxon-core --status
```

Le core fonctionne aussitôt, puis après chaque démarrage du système. Votre compte est ajouté au groupe `paxon` ; après une nouvelle
ouverture de session, `--status` n’a plus besoin de `sudo`.

## Accès depuis le réseau local {#network}

1. Ouvrez les paramètres avec `sudo paxon-core --edit` et inscrivez l’adresse et le port :

    ```toml
    [general]
    listen = "0.0.0.0:7040"
    ```

    `0.0.0.0` désigne tous les réseaux de l’ordinateur, une adresse précise seulement le réseau correspondant. Sans port, 7040
    s’applique ; sans `listen`, seul cet ordinateur est admis. Le core en marche reprend une modification de cette ligne même sans
    redémarrage. Après l’enregistrement, `--edit` vérifie le fichier et redémarre le service.

2. Si un pare-feu est actif, ouvrez le port : `sudo ufw allow 7040/tcp`.

3. Autorisez le portable :

    ```
    sudo paxon-core --system --add-client laptop --qr
    ```

La sortie contient la clé, la ligne d’accès et le code QR. Sur le portable, poursuivez avec [Ajouter un autre ordinateur](page:lan#laptop)
et l’adresse du serveur.

## Accès par le relais {#relay}

```
sudo paxon-core --system --relay wss://relay.paxon.app
sudo paxon-core --system --add-client laptop --qr
```

`listen` et une redirection de port ne sont pas nécessaires. La première commande affiche l’ID de relais ; exécutez-la avant
`--add-client`, pour que la ligne d’accès contienne le relais. `--relay off` le désactive. Pour la confidentialité, voir [Par le
relais](page:relay#privacy).

## Serveurs pour d’autres programmes {#programs}

Sans fenêtre, les [serveurs KISS et AGWPE](page:other-programs) s’activent dans le fichier de paramètres :

```toml
[programs.kiss]
on = true
port = 8001
network = true
allowed = ["192.168.1.20"]
```

`[programs.agwpe]` a les mêmes clés, le port par défaut est 8000. `network` ouvre le serveur à d’autres ordinateurs, `allowed` le limite à
des adresses ou à des réseaux, `radio` à un canal radio portant le nom indiqué par `--check`, et `sent = true` donne aussi aux programmes
les trames émises. `--status` indique l’état des serveurs.

## Gérer les accès {#clients}

| Commande | Effet |
|---|---|
| `sudo paxon-core --system --clients` | énumère le nom, la date d’autorisation et la dernière connexion |
| `sudo paxon-core --system --remove-client laptop` | bloque la clé |
| `sudo paxon-core --system --add-client laptop` | crée une nouvelle clé, l’ancienne perd sa validité |

`--system` désigne les paramètres du service. Sans cette option, les commandes portent sur les paramètres de l’utilisateur de la session.

## Configurer les périphériques {#devices}

Les indicatifs et les périphériques se configurent depuis le portable sous **Outils › Paramètres**. `paxon-core --list-devices` énumère
les ports, les modems et les cartes son du serveur.

Le compte `paxon` appartient aux groupes `dialout` (Arch Linux : `uucp`), `audio` et `plugdev`. Si un port exige un autre groupe,
indiquez-le dans `sudo usermod -aG <group> paxon` et redémarrez le service.

## Sauvegarde {#backup}

```
sudo paxon-core --system --backup /root/paxon.zip --with-keys
```

`--with-keys` inclut les mots de passe et les clés sous forme chiffrée et demande un mot de passe. Pour la restauration, le service doit
être arrêté. `--with-keys` ne concerne alors que les clés pour d’autres ordinateurs et le relais ; omettez-le si l’ordinateur ne remplace
pas celui qui a été sauvegardé :

```
sudo systemctl stop paxon-core
sudo paxon-core --system --restore /root/paxon.zip --with-keys
sudo systemctl start paxon-core
```

## Mise à jour {#update}

```
sudo paxon-core --install-update latest
```

La commande télécharge les paquets de la version la plus récente, les vérifie, les installe et redémarre le service. Le [portable peut
aussi mettre à jour l’autre côté](page:manage-access#update). Le service ne se met pas à jour de lui-même. Si le paquet est désinstallé,
il s’arrête.

::: since 4.0.4061
`paxon-core --self-update` charge le service en cours d’exécution de la même mise à jour et attend qu’il tourne dans la nouvelle version.
Cela ne demande pas `sudo` ; il suffit que votre compte appartienne au groupe `paxon`.
:::

## Journal et état {#log}

| Commande | Sortie |
|---|---|
| `paxon-core --status` | état des périphériques, lisible par une machine avec `--json` ; code de sortie 0 si tout fonctionne, 1 en cas de défaut, 2 si aucun core ne fonctionne |
| `journalctl -u paxon-core -f` | journal en continu |
| `sudo paxon-core --check --system` | vérification des paramètres sans modification |
| `sudo paxon-core --system --diagnosis problem.zip` | paquet de diagnostic sans mots de passe |

Toutes les options figurent dans la [référence](page:reference#core).

## Autres systèmes {#other-systems}

| Système | Installation |
|---|---|
| Linux sans paquet | `paxon-core` tiré du `tar.gz` ; AppImage, uniquement comme service de l’utilisateur : `./Paxon-<version>-x86_64.AppImage --core --install-service --user` |
| Linux sans systemd | `paxon-core --service --config <file>` lancé par le système d’init ; un [exemple pour OpenRC](https://github.com/udvlp/Paxon-NT/blob/main/packaging/linux/paxon-core.openrc) accompagne le code source |
| macOS | `/Applications/Paxon.app/Contents/MacOS/paxon-core --install-service` |
| Windows | option « Installer Paxon Core comme service » du programme d’installation (sans surveillance : `/S /SERVICE`) ; elle crée aussi la règle de pare-feu pour les réseaux privés et les réseaux avec domaine |

## Dépannage {#trouble}

`the core does not start without its settings`
:   `paxon.toml` n’est pas lisible. La ligne précédente indique l’endroit. Corrigez-le avec `sudo paxon-core --edit` ; le service réessaie
    lui-même de démarrer.

`Permission denied` pour `paxon.toml`
:   `sudo chown paxon:paxon /var/lib/paxon/paxon.toml`

Le portable n’atteint pas le serveur
:   Après le démarrage, le journal contient « listens for other computers on 0.0.0.0:7040 ». Si cette ligne manque, `listen` n’est pas
    défini ou le port est occupé. Sinon, un pare-feu bloque l’accès.

Le portable signale une clé inconnue
:   L’accès a été accordé sans `--system` et ne vaut donc pas pour le service.
