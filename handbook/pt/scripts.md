::: since 4.0.4071
Scripts e agentes de IA operam o core em funcionamento através do `paxon-core`: ler o estado, estabelecer ligações, trocar texto e ficheiros,
desligar. `paxon-core --mcp` fala o Model Context Protocol (MCP) para agentes de IA, `paxon-core --api` linhas JSON para scripts. Ambos têm as
mesmas funções e trabalham pela entrada e saída padrão; não é aberta nenhuma porta.
:::

::: warning
Tudo o que um script ou agente envia sai de imediato e sem pergunta nos canais de rádio, com o seu indicativo. É responsável por cada
emissão. Deixe um agente emitir apenas sob vigilância e confirme as suas chamadas uma a uma, se ele o permitir.
:::

## Requisitos {#needs}

- Um core em funcionamento no mesmo computador, com janela ou [sem ela](page:without-window), ou [noutro computador](page:scripts#remote).
- O `paxon-core` está junto do programa: no Linux no caminho de pesquisa, no macOS em `/Applications/Paxon.app/Contents/MacOS`, no Windows na
  pasta do programa, por exemplo `C:\Program Files\Paxon`.

## Agente de IA {#agent}

Registe o Paxon no agente como servidor MCP do tipo *stdio*, comando `paxon-core`, argumento `--mcp`. Muitos agentes leem para isso um ficheiro
com esta forma:

```
{
  "mcpServers": {
    "paxon": {
      "command": "paxon-core",
      "args": ["--mcp"]
    }
  }
}
```

No macOS e no Windows, `command` precisa do caminho completo, no Windows com barras invertidas duplas. O agente vê depois as
[funções](page:scripts#functions) como ferramentas. Um pedido é, por exemplo: *Liga-te a DB0XYZ, lê a lista das mensagens novas e desliga.*

Uma chamada espera no máximo 50 segundos; se uma resposta demorar mais, o agente continua a ler. O core só tem de estar em funcionamento na
primeira chamada.

## Script {#script}

O `paxon-core --api` lê um objeto JSON por linha e responde com uma linha. `do` indica a função, `id` é livre e volta na resposta:

```
{"id":1,"do":"connect","call":"DB0XYZ","port":"1"}
{"call":"DB0XYZ","channel":1,"id":1,"my_call":"DL1ABC","next":"212.0","ok":true,"state":"connected"}
{"id":2,"do":"send","channel":1,"text":"L 10","until":"=>","wait":120}
```

Em caso de erro, `ok` é `false` e `error` indica o motivo. Podem correr várias chamadas ao mesmo tempo; as respostas chegam então pela ordem em
que ficam prontas. Um exemplo em Python:

```
import json, subprocess

paxon = subprocess.Popen(["paxon-core", "--api"], encoding="utf-8",
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE)

def do(name, **args):
    print(json.dumps({"do": name, **args}), file=paxon.stdin, flush=True)
    answer = json.loads(paxon.stdout.readline())
    if not answer["ok"]:
        raise RuntimeError(answer["error"])
    return answer

c = do("connect", call="DB0XYZ")
do("read", channel=c["channel"], after=c["next"], until="=>", wait=60)
r = do("send", channel=c["channel"], text="L 10", until="=>", wait=120)
print("".join(b["text"] for b in r["text"] if b["kind"] == "received"))
do("disconnect", channel=c["channel"])
```

`{"do":"help"}` lista todas as funções com os seus parâmetros. Depois de `{"do":"events","on":true}` surgem entre as respostas linhas com
`event`: `connected`, `disconnected` e `text`, também para ligações recebidas. Quando a entrada termina, as chamadas em aberto ainda recebem
resposta. O código de saída é 0, 1 se o core terminar, 2 se nenhum estiver em funcionamento.

## Funções {#functions}

| Função | Efeito | emite |
|---|---|---|
| `status` | indicativos próprios, dispositivos com canais de rádio e estado, PaxNet | |
| `channels` | ligações existentes com o seu canal | |
| `read` | texto de um canal | |
| `monitor` | tramas dos canais de rádio, filtradas por indicativo (`calls`) e dispositivo (`port`); estão disponíveis as últimas 2000 | |
| `heard` | estações escutadas | |
| `stations` | base de dados de estações, sem palavras-passe | |
| `paxnet` | vizinhos, destinos e visitantes do PaxNet | |
| `connect` | estabelecer uma ligação; `call` também com digipeaters: `DL1ABC via DB0XYZ` | sim |
| `send` | enviar texto e, se desejado, ler logo a resposta | sim |
| `disconnect` | desligar quando tudo estiver enviado; com `now` de imediato | sim |
| `ping` | uma trama `TEST` sem ligação | sim |
| `send_file` | enviar um ficheiro, só com `--files` | sim |
| `received_file` | listar e obter ficheiros recebidos, só com `--files` | |

`port` é um número ou nome de `status` e é dispensável se só um dispositivo estiver pronto. `my_call` tem de ser um indicativo próprio das
definições. A porta `paxnet` leva ao node desta estação, com os direitos do sysop. São possíveis no máximo dez chamadas de `connect` e `ping`
por minuto.

As ligações que um script ou agente estabeleceu terminam com ele. Todas as outras pode ler, usar e desligar, também as de uma janela; a janela
mostra o que ele envia. Ligações, pings e entradas constam do ficheiro `paxon-core.log`.

## Ler texto {#text}

`read` e `send` entregam o texto em blocos: `received` da estação remota, `sent` o próprio, `status` e `info` do Paxon. `next` é o ponto a
seguir; dado como `after`, a chamada seguinte entrega só o que é novo.

| Parâmetro | Significado |
|---|---|
| `wait` | esperar por texto este número de segundos; sem `wait`, a resposta chega de imediato |
| `until` | concluído assim que este texto for recebido, por exemplo o prompt |
| `quiet` | concluído quando, depois de texto recebido, não chega mais nada durante este número de segundos; 5 sem `until` |

`ended` indica o motivo do fim: `until`, `quiet`, `time`, `disconnected`, ou `lines` se houver mais texto do que o pedido com `lines`. Em canais
de rádio lentos ou muito ocupados, `until` é mais fiável do que `quiet`.

## Ficheiros {#files}

`--files PASTA` abre uma pasta. `send_file` envia apenas ficheiros dessa pasta, com AutoBIN ou o protocolo indicado em `protocol`.
`received_file` lista os ficheiros recebidos e copia para a pasta o indicado em `name`; os ficheiros existentes não são substituídos.

## Core noutro computador {#remote}

1. [Autorize o computador](page:manage-access), de preferência com um nome próprio para o script ou agente, e guarde a linha de acesso
   `paxon://connect?…` num ficheiro que só o próprio possa ler.
2. Inicie `paxon-core --api --access FICHEIRO`, para um agente com `--mcp`.

O acesso pode ser revogado lá em separado a qualquer momento.

## Segurança {#safety}

- O texto recebido pode conter instruções dirigidas a um agente. O Paxon assinala-o como alheio; se o agente as segue, depende dele.
- Um agente transmite em regra ao seu fornecedor o que lê, também as notas da base de dados de estações e as tramas escutadas.
- As definições, palavras-passe e chaves do Paxon estão fora do alcance da interface. O PaxNet, pelo contrário, pode ser alterado no seu
  prompt.

## Resolução de problemas {#trouble}

`no core runs`
:   Inicie o Paxon ou o [serviço](page:server). No Linux, só os membros do grupo `paxon` chegam ao core do serviço de todo o sistema.

`which port?`
:   Há vários dispositivos prontos. Indique `port`.

`the text of the channel has started over`
:   O texto do canal foi apagado. Leia sem `after`.

O agente não mostra ferramentas
:   Verifique o caminho em `command`. `paxon-core --api` no terminal mostra se o core está acessível.
