Sem ambiente gráfico, o PaxNet funciona no programa `paxon-core` como serviço. O pacote, o serviço e o acesso a partir do portátil são
descritos em [Servidor e Raspberry Pi](page:server); esta página trata do node.

## Configurar por perguntas {#setup}

```
sudo paxon-core --setup-paxnet
```

O comando pergunta, em alemão ou inglês, o indicativo e os SSID, as portas, os vizinhos, os textos, a palavra-passe de sysop e o acesso para
outros computadores. Enter aceita a predefinição entre parênteses. Só no fim se escrevem as definições e se reinicia o serviço. Executado de
novo, o comando altera as definições existentes.

Em alternativa, configure o node a partir do portátil em **Ferramentas › PaxNet**.

## Ficheiro de definições {#file}

```
sudo paxon-core --edit
```

abre `/var/lib/paxon/paxon.toml` e verifica o ficheiro antes de o aplicar. O PaxNet é aí um dispositivo com `type = "node"`:

```toml
[[devices]]
type = "axudp"
host = "db0abc.example.org"
name = "DB0ABC"

[[devices]]
type = "node"
call = "DB0XYZ"
ssid_high = 3
greeting = "Digipeater Example Hill"
port_numbers = ["1 AXUDP10093 DB0ABC"]
links = ["1 DB0ABC"]
```

- `port_numbers` atribui números aos nomes das portas. Os nomes são mostrados por `paxon-core --check --system`: primeiro introduzir os
  dispositivos, depois verificar, por fim copiar os nomes.
- As portas série indicam-se no ficheiro com o seu nome permanente de `/dev/serial/by-id`; `paxon-core --list-devices` lista-as.
- O core reescreve o ficheiro. Os comentários perdem-se.

Todas as chaves, bem como exemplos para AXUDP, KISS e dois canais de rádio com BBS, estão no
[guia incluído no código-fonte](https://github.com/udvlp/Paxon-NT/blob/main/PAXNET.md). O pacote também o contém.

## Direitos e portas {#rights}

| Dispositivo | Necessário |
|---|---|
| AXUDP | porta UDP na firewall, por exemplo `sudo ufw allow 10093/udp`; atrás de NAT, uma redireção de portas |
| AXIP | `CAP_NET_RAW` |
| IPKISS | `CAP_NET_BIND_SERVICE` para a porta UDP 93, com AXIP `CAP_NET_RAW` |

O serviço recebe direitos com `sudo systemctl edit paxon-core.service`:

```
[Service]
CapabilityBoundingSet=CAP_NET_RAW
AmbientCapabilities=CAP_NET_RAW
```

Depois, reinicie-o com `sudo systemctl restart paxon-core.service`.

## Estado {#status}

```
sudo paxon-core --status
```

indica as portas, os vizinhos, o número de destinos e as estações ligadas. O código de saída é 0 quando tudo funciona sem erros; com
`--json`, a saída é adequada para um sistema de vigilância.

## Prompt no terminal {#node}

```
sudo paxon-core --node DL1ABC
```

liga-o ao node com o seu indicativo, sem palavra-passe e como [sysop](page:paxnet-sysop#commands). `QUIT` ou Ctrl+D termina a ligação. Os
membros do grupo `paxon` não precisam de `sudo` para nenhum dos dois comandos.

## Resolução de problemas {#trouble}

`paxon-core --check --system` comunica erros de escrita, linhas ilegíveis, portas desconhecidas e direitos em falta
:   O código de saída é 0 se não houver nada a assinalar.

O node não arranca
:   `journalctl -u paxon-core -n 50` mostra a causa, na maioria dos casos uma porta cujo dispositivo falta ou um erro no ficheiro.
