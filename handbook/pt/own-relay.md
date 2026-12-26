O `paxon-relay` é um programa de servidor autónomo para o [acesso através de um relay](page:relay). Liga o core e a janela e passa os dados
cifrados destes. Não guarda nada no disco e não tem contas de utilizador.

## Requisitos {#needs}

- Servidor Linux com systemd, `x86_64` ou `aarch64`, acessível a partir da Internet.
- Nome DNS e certificado TLS, por exemplo `relay.example.org`.
- Reverse proxy, por exemplo Caddy ou Apache. O próprio relay usa WebSockets sem cifra.

## Instalar {#install}

O relay tem versões próprias com as tags `relay-v…` na [página das versões](https://github.com/udvlp/Paxon-NT/releases). Transfira
`paxon-relay-<version>-linux-x86_64.tar.gz` ou `-aarch64.tar.gz`, verifique o arquivo com `SHA256SUMS.txt` e execute na pasta
descompactada:

```
sudo install -m 755 paxon-relay /usr/local/bin/
sudo install -D -m 644 relay.toml /etc/paxon-relay/relay.toml
sudo install -m 644 paxon-relay.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now paxon-relay
```

O relay está à escuta em `127.0.0.1:8080` com um utilizador próprio, criado no arranque. Outro endereço define-se em `ExecStart` com
`sudo systemctl edit paxon-relay`; `--listen` na unit tem precedência sobre `listen` no ficheiro.

## Reverse proxy {#proxy}

Caddy:

```
relay.example.org {
    reverse_proxy 127.0.0.1:8080
}
```

Apache com os módulos `proxy`, `proxy_http` e `ssl`:

```
<VirtualHost *:443>
    ServerName relay.example.org
    SSLEngine on
    SSLCertificateFile /path/to/fullchain.pem
    SSLCertificateKeyFile /path/to/privkey.pem
    ProxyPass / http://127.0.0.1:8080/ upgrade=websocket timeout=660
</VirtualHost>
```

Sem `timeout=660`, o Apache termina as sessões inativas ao fim do seu `Timeout` geral, muitas vezes 60 segundos.

Defina também `trust_proxy = true` em `/etc/paxon-relay/relay.toml` e reinicie o relay. Os limites por endereço aplicam-se então aos clientes
e não ao proxy.

## Introduzir no Paxon {#paxon}

1. No computador do rádio, em **Acessível a partir de outros computadores**, clique em **Mais**.
2. Introduza `wss://relay.example.org` e clique em **Aplicar**. Sem janela:
   `sudo paxon-core --system --relay wss://relay.example.org`.
3. Dê os acessos de novo ou altere nos outros computadores o endereço do relay, segundo [Alterar o acesso](page:manage-access#change).

As chaves e o ID do relay continuam válidos ao mudar de relay.

## Limites {#limits}

As predefinições estão em `relay.toml`, como comentários. Os valores mais importantes da secção `[limits]`:

| Chave | Predefinição | Significado |
|---|---|---|
| `sessions_per_core` | 8 | sessões simultâneas por core |
| `session_bytes_per_second` | 32000 | velocidade por sentido em bytes/s, 0 = ilimitada |
| `core_bytes_per_day` | 200000000 | quantidade de dados por core e dia (UTC) em bytes, 0 = ilimitada |
| `session_idle_ms` | 600000 | fim de uma sessão inativa |
| `cores_per_ip` | 16 | cores por endereço |
| `logins_per_ip` | 30 | inícios de sessão por endereço em 10 minutos |
| `failures_per_ip` | 20 | tentativas falhadas por endereço em 10 minutos |

A secção `[push]` diz respeito apenas às notificações da app e fica vazia.

## Vigilância e atualização {#monitoring}

- `https://relay.example.org/health` responde `ok`, a página inicial indica a versão.
- `journalctl -u paxon-relay -f` mostra inícios de sessão, sessões e contadores por hora, mas nem conteúdos nem endereços IP.
  `PAXON_RELAY_LOG=debug` na unit acrescenta as ligações recusadas.
- Para atualizar, substitua `/usr/local/bin/paxon-relay` e execute `sudo systemctl restart paxon-relay`. As sessões em curso terminam; o core
  e a janela voltam a ligar-se por si.

## Resolução de problemas {#trouble}

`502 Bad Gateway`
:   O relay não está a funcionar ou está à escuta num endereço diferente do indicado no proxy.

Página inicial acessível, o core não inicia sessão
:   O proxy não deixa passar o upgrade para WebSocket. No Apache é necessário `upgrade=websocket` em `ProxyPass`.

As sessões terminam ao fim de um minuto
:   Falta `timeout=660`.

Os computadores são recusados de vez em quando
:   Sem `trust_proxy = true`, todos os clientes contam como um só endereço e atingem os limites em conjunto.
