O sysop altera as definições do node no prompt, também via rádio. Os comandos correspondem em grande parte aos do FlexNet.

## Palavra-passe {#password}

Introduza em **Ferramentas › PaxNet** uma **Palavra-passe de sysop** com pelo menos 20 caracteres, de preferência mais de 40 caracteres
aleatórios. Uma mais curta desativa o acesso a partir de fora. Não pode ser alterada via rádio.

## Início de sessão {#login}

```
=>sysop
DB0XYZ> 6 9 7 23 16
```

Os números são posições na palavra-passe, contadas a partir de 1. A resposta contém os caracteres dessas posições, por esta ordem e sem
espaços; antes e depois pode haver qualquer texto, e a linha pode ter no máximo 80 caracteres. Em caso de êxito, o node responde `*** ok`;
em caso de insucesso, aparece apenas o prompt. `MODE` mostra se o início de sessão ainda é válido.

O próprio Paxon responde ao desafio se, para a estação, estiver introduzida uma palavra-passe do tipo **Sysop** com o método `BayCom`; ver
[Palavras-passe](page:passwords).

Depois de três respostas erradas, a estação fica bloqueada nesta porta durante 60 minutos. `*** not possible` significa bloqueio ou falta de
palavra-passe. O início de sessão vale até ao fim da ligação.

::: warning
Tudo o que é transmitido pode ser lido por terceiros. Cada início de sessão revela cinco caracteres da palavra-passe, e os indicativos do
remetente podem ser falsificados. Depois do início de sessão, tudo nesta ligação é considerado do sysop: quem emitir com o mesmo indicativo
pode introduzir comandos. Use uma palavra-passe longa e aleatória só para este node e mude-a depois de muitos inícios de sessão.
:::

## Operador no computador {#local}

Através do canal «PaxNet» na caixa de diálogo **Ligar** e com `paxon-core --node`, é sysop sem palavra-passe. Aqui, as alterações valem de
imediato e sem confirmação.

## Comandos {#commands}

| Comando | Efeito |
|---|---|
| `MY DB0XYZ 0 9` | indicativo e intervalo de SSID |
| `L 2 DB0ABC` | introduz um vizinho, linha como na página [Vizinhos](page:paxnet-neighbours#add) |
| `L - 2 DB0ABC` | remove um vizinho |
| `MODE` | portas com propriedades e TX-Delay |
| `MODE 1 +mk` | redefine as propriedades da porta 1; o que não é indicado fica desligado |
| `P N 2 5` | a porta 5 recebe o número 2 |
| `P I 30` | minutos até os utilizadores inativos serem desligados, como `SET TIMEOUT` |
| `P T 25 1` | TX-Delay da porta 1, em 10 ms |
| `SET ALIAS GIESS` | alias no NET/ROM |
| `SET HORIZON 3000` | horizonte, do mesmo modo `NODES`, `CONNECTS`, `TIMEOUT` |
| `READ I` | mostra um texto ou uma lista |
| `WRITE I` | substitui um texto ou uma lista |
| `KILL 12` | termina uma ligação, número indicado por `USERS` |
| `RESET 2 DB0ABC` | restabelece o link com o vizinho |
| `COMMIT` | confirma as alterações à experiência (até 4.0.4073 `OK`) |

Depois do início de sessão, `H` lista também estes comandos.

Caracteres para `MODE`: `+` liga o PaxNet na porta, `-` desliga, `a` encontrar por si os vizinhos FlexNet, `m` mestre DAMA, `n` `NODES`, `k`
só nodes, `p` só para o PaxNet.

::: since 4.0.4066
Nos canais com a propriedade [só acesso](page:paxnet-ports#access) só valem `+` e `-`.
:::

Depois de `P T`, a porta reinicia; as suas ligações terminam nessa altura.

Uma porta pela qual está ligado só reinicia ou desaparece 10 segundos depois da resposta, para que esta ainda lhe chegue; qualquer outra, de
imediato (até à 4.0.4074, todas as portas em funcionamento ao fim de 20 segundos). Se chegar por NET/ROM, todas as portas em funcionamento
esperam.

::: since 4.0.4060
| Comando | Efeito |
|---|---|
| `MONITOR` | mostra as tramas de todas as portas até uma linha vazia |
| `MONITOR 1 DL*` | só a porta 1 e só os indicativos que correspondem ao padrão; também são possíveis várias portas |

`TRACE` faz o mesmo. O node não mostra as tramas da própria ligação nem as das ligações de outros sysops que também usam `MONITOR`, mesmo
noutro node da frequência, pois cada linha provocaria novas tramas. Por NET/ROM não se veem os links entre nodes NET/ROM. Se o link não
acompanhar, são omitidas linhas: `*** 12 frames lost`.
:::

::: since 4.0.4065
| Comando | Efeito |
|---|---|
| `PING 1:DB0ABC` | cinco tramas TEST para uma estação e o tempo das respostas em ms, até ser introduzida uma linha; sem porta, o node escolhe o caminho como com `CONNECT` |
| `CAL 2 5` | a porta 2 envia durante 5 minutos um sinal de teste para ajustar o desvio; sem número, um minuto; no máximo 60; `CAL 2 0` termina-o |
| `TALK * Reinício às 20 h` | envia uma linha a todos os que estão no prompt e no convers |
| `STAT R` | repõe a zero os contadores de `STAT` e `PARMS`; `STAT` mostra depois desde quando contam |
| `P P 63 1` | persistência da porta 1, de 0 a 255 |
| `P W 10 1` | slottime da porta 1, em 10 ms |
| `RESET 2` | fecha a porta 2 e volta a abri-la, por exemplo se o TNC estiver bloqueado |
| `MODE` | mostra também a persistência, o slottime e o estado: `ok`, `starting`, `down` com a duração da falha ou o tempo até ao reinício |

`CAL` está disponível com 6PACK, SRP, PR430 e o soundmodem, que envia `Mark` e `Space` alternadamente, ver
[Calibrar](page:devices#calibrate). Entretanto, as ligações na porta ficam em espera, incluindo a sua.

O que se aplica a `P T` aplica-se também a `P P` e `P W`. Também `RESET 2` termina as ligações da porta. Se essa porta for o seu único
acesso ao node, um reinício falhado deixa-o de fora.
:::

::: since 4.0.4074
`P T`, `P P` e `P W` têm efeito de imediato e sem reinício; as ligações mantêm-se. Só um modem AATiS e um TNC com IPKISS reiniciam.

| Comando | Efeito |
|---|---|
| `ATTACH 16 AXUDP 192.0.2.1 L1234 D2345 DB0ABC` | porta 16 por AXUDP para este endereço: porta UDP própria 1234, lá 2345, nome DB0ABC |
| `ATTACH 17 AXIP node.example.org` | porta 17 por AXIP |
| `ATTACH 18 IPKISS 192.0.2.9` | porta 18 por IPKISS para um TNC; seguido de `AXIP`: diretamente sobre IP, de `NOCRC`: o TNC não envia soma de verificação |
| `ATTACH 3 6PACK /dev/ttyUSB0 38400 K1 2m` | porta 3 com um TNC 6PACK nesta porta série: 38400 baud, TNC 1 no anel, nome 2m |
| `ATTACH 4 KISS COM3 9600` | porta 4 com um TNC KISS |
| `ATTACH 5 DIREWOLF localhost` | porta 5 por Direwolf no mesmo computador |
| `ATTACH` | as portas que `ATTACH` pode criar, cada uma como linha para escrever |
| `ATTACH ?` | portas série do computador e as portas que as usam |
| `DETACH 16` | remove a porta 16 |

| Dispositivo | Opções após a porta série ou o endereço |
|---|---|
| `6PACK`, `SRP` | velocidade, `K`: número do TNC no anel |
| `KISS` | velocidade, `K`: porta KISS, `SMACK`, `RMNC` ou `NOCRC`: soma de verificação |
| `TNC7MULTI` | velocidade, `R`: velocidade no canal |
| `PR430` | nenhuma |
| `AATIS` | em vez da porta série `AS296` ou `AS607`, pode ser omitido; velocidade no canal |
| `DIREWOLF`, `AGWPE` | `D`: porta TCP, `K`: canal de rádio |

As opções e o nome podem ser omitidos; as portas UDP são então 10093 com AXUDP e 93 com IPKISS. Se o número já estiver ocupado, a porta
recebe os novos valores e mantém os que não são indicados, o seu número e os seus vizinhos. Uma porta nova funciona de imediato. Uma porta
em funcionamento reinicia ou desaparece; as suas ligações terminam. Por rádio, ambos os comandos ficam primeiro [à
experiência](page:paxnet-sysop#trial). Depois de `DETACH`, os vizinhos continuam registados para o número; `L -` remove-os.

Em Linux, o serviço precisa de [direitos](page:paxnet-headless#rights) para AXIP e IPKISS, que só se concedem no computador. Configure-os
antes do primeiro `ATTACH`: sem eles a porta fica registada, mas não funciona, e `MODE` mostra `down`.

Outro TNC no mesmo anel, ou outra porta KISS do mesmo TNC, assume a velocidade e os restantes valores do primeiro. TXDELAY, persistência e
slottime ajustam-se com `P T`, `P P` e `P W`. O soundmodem, os TNC em hostmode, os modems PACTOR, o FlexNet e o AXUDP para utilizadores
configuram-se no computador.
:::

## Textos e listas {#texts}

| Letra | Conteúdo |
|---|---|
| `C` | saudação |
| `I`, `A`, `H` | respostas a `INFO`, `AKTUELL`, `HELP` |
| `B` | beacons |
| `S` | caminhos de procura para `FIND` |
| `T` | canais num mesmo emissor |
| `V` | parceiros do convers |
| `X` | lista de bloqueio |

::: since 4.0.4060
`M` corresponde aos [comandos próprios](page:paxnet-setup#commands) do node. As alterações valem de imediato.
:::

::: since 4.0.4069
`R` contém os quadros da [BBS](page:paxnet-mailbox#setup), um por linha como `nome [dias] [S] descrição`. As alterações valem de imediato.
:::

`WRITE` recebe linhas até surgir `/EX`. `/AB` rejeita o que foi introduzido. Um texto pode ter 8000 caracteres.

## Alterações à experiência {#trial}

O que poderia deixar o sysop de fora vale, via rádio, primeiro durante 10 minutos:

```
=>l 1 db0def >
*** ok, on trial for 10 min: reconnect and enter SYSOP and COMMIT to keep it
```

1. Termine a ligação e ligue-se de novo ao node.
2. Inicie sessão com `SYSOP`.
3. Introduza `COMMIT` (até 4.0.4073 `OK`); a resposta é `*** kept`.

Sem `COMMIT`, o PaxNet repõe o estado anterior no fim do prazo. Valem de imediato `SET TIMEOUT`, os textos, os beacons, os caminhos de procura e
os parceiros do convers.

::: since 4.0.4074
| Comando | Efeito |
|---|---|
| `PENDING` | mostra as alterações à experiência como linhas para escrever, com o indicativo do sysop, e o tempo restante |
| `ROLLBACK` | repõe de imediato o estado anterior, mesmo sem uma nova ligação |

Se para `ROLLBACK` tiver de reiniciar ou desaparecer a porta pela qual está ligado, isso acontece após 10 s; até lá o PaxNet não aceita
alterações à experiência.
:::

## Registo {#log}

Os inícios de sessão e as alterações constam, com o indicativo, do registo `paxon-core.log`.
