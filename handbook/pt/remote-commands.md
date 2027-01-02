As estações ligadas controlam o Paxon com linhas que começam por `//`: pedem informações sobre a estação, acionam um toque de chamada ou
acedem a ficheiros partilhados. Os comandos permitidos definem-se em geral e por estação.

## Exemplos {#example}

```
//h                 lista dos comandos permitidos
//i                 informação sobre a estação
//ri                toque de chamada no seu computador
//r report.txt      enviar um ficheiro
//q                 texto de despedida e fim da ligação
```

As respostas começam por `<Paxon>:`. Não se distinguem maiúsculas de minúsculas e os comandos podem ser abreviados.

Os comandos só são executados para estações do tipo **Terminal** e para as de tipo desconhecido. Com BBS e digipeaters não têm efeito, para
que as mensagens lidas não desencadeiem comandos. O tipo é definido na [base de dados de estações](page:stations#general).

## Lista de comandos {#commands}

| Comando | Abreviatura | Efeito | Predefinição |
|---|---|---|---|
| `//help` | `//h` | lista os comandos permitidos | ativo |
| `//info` | `//i` | envia a informação sobre a estação | ativo |
| `//news` | `//ne` | envia as novidades | ativo |
| `//name Anna` | `//n` | regista o nome na base de dados de estações | ativo |
| `//echo text` | `//e` | devolve o texto | ativo |
| `//rtt` | `//rt` | mede o tempo de ida e volta (RTT) | ativo |
| `//mheard` | `//mh` | mostra as últimas dez estações ouvidas | ativo |
| `//time` | `//ti` | mostra a data e a hora, também em UTC | ativo |
| `//uptime` | `//up` | mostra o tempo de funcionamento do programa | ativo |
| `//ring` | `//ri` | aciona o toque de chamada | ativo |
| `//version` | `//v` | mostra a versão do programa | ativo |
| `//comp on` | `//comp` | ativa a [compressão](page:remote-commands#compression) da ligação, `off` desativa-a | ativo |
| `//sid` | `//sid` | envia a identificação do programa (SID) | ativo |
| `//binmode` | `//bin` | mostra ou escolhe o protocolo binário: `didadit`, `autobin` | ativo |
| `//quit` | `//q` | envia o texto de despedida e desliga | ativo |
| `//disconnect` | `//dis` | desliga sem texto de despedida | ativo |
| `//sys` | `//sys` | início de sessão como sysop, requisito para `//delete` | ativo |
| `//dir` | `//dir` | lista a pasta partilhada | inativo |
| `//cd folder` | `//cd` | muda de subpasta | inativo |
| `//read file` | `//r` | envia um ficheiro | inativo |
| `//delete file` | `//del` | elimina um ficheiro, só depois de `//sys` | inativo |
| `//cstatus` | `//cs` | mostra as ligações existentes | inativo |
| `//activity` | `//ac` | mostra o tempo desde a última entrada | inativo |

::: since 4.0.4074
Se foi o próprio a estabelecer a ligação, `//echo` põe `> ` antes do texto, a não ser que este comece por `//`. Assim, uma mensagem lida numa
BBS não reconhecida não pode desencadear aí nenhum comando.
:::

## Compressão {#compression}

Com `//comp on` pode também pedir à estação remota que, a partir daí, comprima cada trama I; o Paxon comprime igualmente as suas.
`//comp off` termina isso. O método é o do TNT e do LinPac e poupa cerca de um terço em texto.

## Permissões {#allow}

![A página «Remoto» das definições](scene:remote-commands)

*Em geral*
:   **Ferramentas › Definições › Controlo remoto**

*Por estação*
:   **Ferramentas › Estações**, página **Controlo remoto**, com precedência sobre a definição geral. Uma entrada sem SSID pode bloquear
    comandos para todos os SSID, mas não permiti-los.

Os textos para `//info`, `//news` e `//quit` estão em **Ferramentas › Definições › Textos**.

## Acesso a ficheiros {#files}

1. Defina a pasta partilhada em **Ferramentas › Definições › Ficheiros**, em **Remoto**. A predefinição é «Paxon» na pasta de
   documentos.
2. Permita `dir`, `cd` e `read`, em geral ou para determinadas estações.

O acesso está limitado a esta pasta e às suas subpastas.

## Início de sessão como sysop {#sysop}

`//delete` pressupõe um início de sessão com `//sys`. A palavra-passe regista-se na estação que vai iniciar sessão:
[Palavras-passe](page:passwords#add), **Tipo** **Sysop**, **Método** `MD5`. O outro lado precisa da mesma palavra-passe.

A `//sys`, o Paxon responde com um desafio de dez algarismos. O outro lado responde no espaço de cinco linhas com o hash MD5 dos algarismos
e da palavra-passe; o próprio Paxon calcula-o. Após três tentativas falhadas, o início de sessão fica bloqueado para esta ligação.

## Segurança {#security}

- O AX.25 não autentica os indicativos. As permissões por estação não protegem, por isso, contra um indicativo de origem falsificado.
- O desafio e a resposta de `//sys` podem ser lidos no canal e permitem ataques offline. Use uma palavra-passe longa que sirva só para
  este fim.
- Se houver mais de 100 tramas na fila de emissão, o Paxon ignora os comandos seguintes.
