Um vizinho é outro node com o qual o PaxNet mantém uma ligação permanente e troca destinos. Os dois operadores introduzem o link.

![Quatro nodes com FlexNet e NET/ROM, e o que DB0XYZ conhece deles](drawing:paxnet-net)

## Introduzir vizinhos {#add}

1. Configure o percurso como dispositivo, por exemplo [AXUDP](page:axudp).
2. Consulte em **Ferramentas › PaxNet**, na página **Canais**, o número da porta do canal.
3. Introduza na página **Vizinhos** uma linha por vizinho.
4. Em percursos só de link, desmarque **Os utilizadores podem ligar-se**. O vizinho e tudo o que chega através dele continua a ser admitido.

![Três vizinhos: FlexNet, NET/ROM e uma BBS](scene:paxnet-neighbours)

Estrutura de uma linha: `porta indicativo [digipeaters] [tipo] [número] [carácter]`

| Linha | Vizinho |
|---|---|
| `2 DB0ABC` | FlexNet na porta 2 |
| `1 DB0ABC DB0DIG` | FlexNet na porta 1 através do digipeater DB0DIG |
| `3 DB0NET NETROM 192` | NET/ROM com qualidade 192 |
| `3 DB0NET INP3` | NET/ROM com INP3 |
| `1 DB0MBX-8 LOCAL` | estação sem protocolo de rede, ver [BBS no node](page:paxnet-local) |

## FlexNet {#flexnet}

Os custos são tempos em 1/10 s. O PaxNet mede cada link continuamente e escolhe o caminho com a menor soma. Um carácter no fim da linha
restringe o que é anunciado:

| Carácter | Efeito |
|---|---|
| `-` | o próprio vizinho não é anunciado aos outros |
| `!` | os destinos do vizinho não são anunciados aos outros |
| `>` | ambos |
| `)` | ambos, e os utilizadores não veem o vizinho |
| `+` | custo aumentado em 2000, só caminho de reserva |
| `=` | os destinos do vizinho não são anunciados aos outros, e ele próprio não recebe destinos |
| `<` | o vizinho não recebe destinos |

::: since 4.0.4070
Se um caminho falhar ou piorar, o PaxNet toma logo outro quando o custo deste mostra que não volta a passar pelo próprio PaxNet. Caso
contrário, retira o destino e espera que os vizinhos o saibam: 30 s e dois tempos do link mais lento, no máximo 5 minutos enquanto os custos
anunciados ainda subirem. Durante esse tempo, o destino falta na lista.

Um link que falha mais de três vezes numa hora custa mais 20 por cada falha adicional, até essa falha ter mais de uma hora. Se o PaxNet
tiver de repetir tramas, o custo sobe com a proporção delas: se uma em cada duas tramas sair duas vezes, o tempo próprio conta uma vez e
meia, no máximo quatro vezes. Se um link ficar de repente mais lento, o seu custo sobe ao fim de três medições.

Se um pedido de ligação voltar ao PaxNet por outros nodes ou o link falhar durante o estabelecimento, o PaxNet tenta uma vez por outro
caminho. Se não houver nenhum, quem chama recebe logo uma recusa. Se a estação chamada não responder ou recusar, não há mais tentativas.
:::

Com **Encontrar por si os vizinhos FlexNet**, na página **Canais**, os nodes de um canal comum chamam-se com tramas UI para `FLXNET` e
estabelecem o link sem qualquer entrada. Isto é adequado para canais em que só trabalham nodes conhecidos.

::: since 4.0.4071
Uma estação encontrada assim só conta como node depois de ter enviado o init FlexNet pelo link. Até lá, tem apenas os direitos de um
utilizador: se se ligar ao PaxNet e enviar texto, ou nada durante 30 segundos, recebe o prompt.
:::

## NET/ROM {#netrom}

1. Atribua na página **Rede** um **Alias** com seis caracteres no máximo. Sem alias, o NET/ROM está desligado.
2. Introduza o vizinho com `NETROM` e a qualidade, ou com `INP3`.
3. Marque para o canal **NET/ROM: enviar e aceitar NODES**, se aí se pretenderem broadcasts. Com INP3, os vizinhos trocam os seus destinos
   através do link.

O PaxNet alcança os vizinhos NET/ROM e os nodes atrás deles por circuitos, os destinos FlexNet pela camada 2.

## Outro lado {#other-side}

Nos exemplos, o PaxNet é DB0XYZ em `paxnet.example.org`; os dois lados usam a porta UDP 10093.

### (X)NET {#xnet}

Em `AUTOEXEC.NET`, porta 1:

```
att ip0 axudp 1 1 l10093 d10093 <IP of DB0XYZ>
router flexnet add 1 DB0XYZ
```

Para NET/ROM e INP3, em vez da segunda linha:

```
po 1 acon 1
po 1 quality 200
router bc add 1 DB0XYZ
```

O (X)NET responde sempre ao endereço e à porta introduzidos. Por isso, atrás de NAT é necessária uma redireção de portas do lado do PaxNet.

### LinBPQ {#linbpq}

Em `bpq32.cfg` para NET/ROM:

```
PORT
 PORTNUM=2
 ID=AXUDP
 DRIVER=BPQAXIP
 QUALITY=200
 CONFIG
 UDP 10093
 BROADCAST NODES
 MAP DB0XYZ paxnet.example.org UDP 10093 B
ENDPORT

ROUTES:
DB0XYZ,200,2
***
```

O INP3 precisa de `ENABLEINP3=1` na porta, da rota `DB0XYZ,200,2,0,0,0,1` e, a nível global, de `PREFERINP3ROUTES=1`. O LinBPQ descarta as
tramas de estações sem entrada `MAP`; isto não afeta as ligações por NET/ROM.

### FlexNet32 {#flexnet32}

1. Acrescente no FlexNet um canal com o controlador AXIP. Introduza o endereço IPv4 e a porta UDP do PaxNet e a porta própria; por
   predefinição, 93.
2. Introduza DB0XYZ como link neste canal.

O FlexNet32 verifica o endereço e a porta do remetente. Atrás de NAT, o router tem de manter a porta inalterada.

### PaxNet {#paxnet}

Os dois lados introduzem o dispositivo e a linha do vizinho. Se a linha faltar num dos lados, o node aparece aí como um utilizador comum no
prompt.

## Caminhos de procura para FIND {#find}

O `FIND` chama em todos os canais em que os utilizadores podem ligar-se. As entradas em **Caminhos de procura para FIND** substituem esta
predefinição, por exemplo `1` para a porta 1 diretamente e `1 DB0DIG` através de um digipeater.

O caminho de procura `14 DB0ABC` passa por um node vizinho: este transmite a chamada e encontra assim estações no seu acesso de utilizadores.
Com FlexNet é preciso acrescentar o SSID da porta dos utilizadores, por exemplo `14 DB0ABC-3`. Cada acesso é um caminho de procura
próprio; a resposta indica aquele em que a estação está.

::: since 4.0.4064
O node do caminho de procura não tem de ser vizinho: o PaxNet insere ele próprio os nodes intermédios, como com `CONNECT`, mesmo que o
caminho passe por outra porta. A porta indicada vale se o PaxNet ouvir aí esse node diretamente ou não conhecer nenhum caminho até ele.
:::

O próprio PaxNet transmite a chamada de procura de outro node, por uma estação que não conhece, em todas as portas dos utilizadores.

## Definições da rede {#settings}

| Definição | Significado |
|---|---|
| **Alias** | nome no NET/ROM, vazio: sem NET/ROM |
| **Enviar NODES a cada** | intervalo dos broadcasts em minutos, por predefinição 60, 0 = nunca |
| **Horizonte** | os destinos FlexNet com este tempo ou mais são omitidos, 16 a 5000, por predefinição 3000 |
| **Caminhos de procura para FIND** | portas e digipeaters para o `FIND` |

## Resolução de problemas {#trouble}

O estado é mostrado por `LINKS` no prompt e por **Ver › Estado do PaxNet**, as tramas pelo [monitor](page:monitor).

Estado **a ligar**
:   O vizinho não responde. Verifique o percurso, o número da porta e o indicativo, incluindo o SSID.

Estado **em espera**
:   A camada 2 está estabelecida, mas o protocolo de rede não responde: no outro lado falta a entrada, ou está configurado para o outro
    protocolo.

Estado **ligado**, mas sem destinos
:   No FlexNet, a primeira troca depois de estabelecido o link demora até alguns minutos. Se a lista continuar vazia, um carácter na linha
    do outro lado retém os destinos.

Custo 600 pouco depois de estabelecido o link
:   O tempo ainda não foi medido. O valor desce com as medições seguintes. Depois de uma falha do link, o FlexNet mostra durante mais tempo
    aos seus utilizadores custos mais altos, porque a sua média começa em 600; o PaxNet desconta isso a partir da versão 4.0.4070.

«Linha não compreendida»
:   A ordem das indicações não está certa ou falta o número da porta.
