`paxon-relay` est un programme serveur autonome pour l’[accès par un relais](page:relay). Il met en relation le core et la fenêtre et
transmet leurs données chiffrées. Il n’enregistre rien sur le disque et ne connaît pas de comptes utilisateur.

## Prérequis {#needs}

- Serveur Linux avec systemd, `x86_64` ou `aarch64`, joignable depuis Internet.
- Nom DNS et certificat TLS, par exemple `relay.example.org`.
- Reverse proxy, par exemple Caddy ou Apache. Le relais lui-même parle des WebSockets non chiffrés.

## Installer {#install}

Le relais a ses propres versions, avec les tags `relay-v…`, sur la [page des versions](https://github.com/udvlp/Paxon-NT/releases).
Téléchargez `paxon-relay-<version>-linux-x86_64.tar.gz` ou `-aarch64.tar.gz`, vérifiez l’archive avec `SHA256SUMS.txt` et exécutez dans le
dossier décompressé :

```
sudo install -m 755 paxon-relay /usr/local/bin/
sudo install -D -m 644 relay.toml /etc/paxon-relay/relay.toml
sudo install -m 644 paxon-relay.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now paxon-relay
```

Le relais écoute sur `127.0.0.1:8080`, sous un utilisateur à part créé au démarrage. Une autre adresse se fixe dans `ExecStart` avec
`sudo systemctl edit paxon-relay` ; `--listen` dans l’unité est prioritaire sur `listen` dans le fichier.

## Reverse proxy {#proxy}

Caddy :

```
relay.example.org {
    reverse_proxy 127.0.0.1:8080
}
```

Apache avec les modules `proxy`, `proxy_http` et `ssl` :

```
<VirtualHost *:443>
    ServerName relay.example.org
    SSLEngine on
    SSLCertificateFile /path/to/fullchain.pem
    SSLCertificateKeyFile /path/to/privkey.pem
    ProxyPass / http://127.0.0.1:8080/ upgrade=websocket timeout=660
</VirtualHost>
```

Sans `timeout=660`, Apache met fin aux sessions inactives après son `Timeout` général, souvent 60 secondes.

Placez en outre `trust_proxy = true` dans `/etc/paxon-relay/relay.toml` et redémarrez le relais. Les limites par adresse valent alors pour
les clients et non pour le proxy.

## Inscrire dans Paxon {#paxon}

1. Sur l’ordinateur radio, cliquez sur **Plus** sous **Accessible depuis d’autres ordinateurs**.
2. Saisissez `wss://relay.example.org` et cliquez sur **Appliquer**. Sans fenêtre :
   `sudo paxon-core --system --relay wss://relay.example.org`.
3. Accordez de nouveau les accès, ou modifiez l’adresse du relais sur les autres ordinateurs sous [Changer
   l’accès](page:manage-access#change).

Les clés et l’ID de relais restent valables quand on change de relais.

## Limites {#limits}

Les valeurs par défaut figurent en commentaire dans `relay.toml`. Les plus importantes, dans la section `[limits]` :

| Clé | Par défaut | Signification |
|---|---|---|
| `sessions_per_core` | 8 | sessions simultanées par core |
| `session_bytes_per_second` | 32000 | débit par sens en octets/s, 0 = illimité |
| `core_bytes_per_day` | 200000000 | quantité de données par core et par jour (UTC) en octets, 0 = illimité |
| `session_idle_ms` | 600000 | fin d’une session inactive |
| `cores_per_ip` | 16 | cores par adresse |
| `logins_per_ip` | 30 | connexions par adresse en 10 minutes |
| `failures_per_ip` | 20 | échecs par adresse en 10 minutes |

La section `[push]` ne concerne que les notifications de l’app et reste vide.

## Surveillance et mise à jour {#monitoring}

- `https://relay.example.org/health` répond `ok`, la page d’accueil indique la version.
- `journalctl -u paxon-relay -f` montre les connexions, les sessions et des compteurs horaires, mais ni contenus ni adresses IP.
  `PAXON_RELAY_LOG=debug` dans l’unité y ajoute les liaisons rejetées.
- Pour la mise à jour, remplacez `/usr/local/bin/paxon-relay` et exécutez `sudo systemctl restart paxon-relay`. Les sessions en cours se
  terminent ; le core et la fenêtre se reconnectent d’eux-mêmes.

## Dépannage {#trouble}

`502 Bad Gateway`
:   Le relais ne fonctionne pas ou écoute sur une autre adresse que celle indiquée dans le proxy.

Page d’accueil joignable, mais le core ne se connecte pas
:   Le proxy ne transmet pas l’upgrade WebSocket. Avec Apache, `upgrade=websocket` est nécessaire dans `ProxyPass`.

Les sessions se terminent au bout d’une minute
:   `timeout=660` manque.

Des ordinateurs sont rejetés par moments
:   Sans `trust_proxy = true`, tous les clients comptent comme une seule adresse et atteignent ensemble les limites.
