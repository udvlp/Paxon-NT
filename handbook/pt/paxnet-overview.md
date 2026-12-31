O PaxNet é o node no Paxon. Interliga vários canais de rádio e percursos IP: as estações ligam-se a ele, indicam no prompt o seu destino e
são passadas para lá. Com os nodes vizinhos troca destinos por FlexNet e NET/ROM.

Para a operação como terminal, o PaxNet não é necessário. Está desligado até o configurar.

![Utilizadores, vizinhos e o próprio terminal no PaxNet](drawing:paxnet)

## Funções {#functions}

| Área | Funções |
|---|---|
| Utilizadores | prompt com os comandos do FlexNet, ligações por todos os canais, procura de estações, convers |
| Trânsito | ligações através do node, com uma ligação própria por troço; as tramas UI são repetidas |
| FlexNet | medição dos tempos de percurso, destinos, procura de caminhos, compressão de cabeçalhos, os vizinhos encontram-se por si |
| NET/ROM | `NODES`, circuitos, INP3 |
| Canal de rádio | mestre DAMA, vários canais num mesmo emissor |
| Funcionamento | beacons, lista de bloqueio, manutenção pelo sysop via rádio, reinício curto sem perda das ligações |

Não está incluído um router IP. Uma BBS existente pode ser [integrada](page:paxnet-local).

::: since 4.0.4069
O PaxNet tem também uma [BBS própria](page:paxnet-mailbox) para mensagens no node, sem store and forward.
:::

## Canais {#channels}

O PaxNet trabalha em todos os dispositivos em que o próprio Paxon executa a camada 2: AXUDP, AXIP, IPKISS, 6PACK, KISS série e sobre TCP,
SRP, modems AATiS, TNC7multi, PR430, AGWPE e soundmodem. Os TNC em hostmode e `PC/FlexNet` executam a camada 2 no dispositivo e não servem
para links com vizinhos.

::: since 4.0.4066
Como [acesso](page:paxnet-ports#access) para os utilizadores, o PaxNet usa também os TNC em hostmode e o `PC/FlexNet`.
:::

## Parceiros experimentados {#tested}

| Software | Experimentado |
|---|---|
| (X)NET 1.39 | FlexNet, NET/ROM, INP3, convers, como slave do mestre DAMA |
| LinBPQ 6.0.26 | NET/ROM, INP3; FlexNet com a extensão FlexNet |
| FlexNet32 3.3g | FlexNet por AXUDP |
| conversd-saupp 1.70a | convers por TCP |

## Modo de funcionamento {#mode}

O node funciona no core, um por core. Com o PaxNet ligado, este continua depois da última janela, até terminar a sessão no computador. Para
o funcionamento permanente é adequado o [serviço](page:without-window#system-service), também num
[computador sem ambiente gráfico](page:paxnet-headless).

## Licença {#licence}

Um node via rádio é uma estação que trabalha automaticamente. Consoante o país, são para isso necessários um indicativo próprio ou uma
licença especial, na Alemanha da Bundesnetzagentur. Esclareça isto antes de o PaxNet emitir num canal de rádio. Para o conhecer basta um
percurso AXUDP.

## Páginas desta parte {#pages}

| Tarefa | Página |
|---|---|
| Pôr o node em funcionamento | [Configurar o PaxNet](page:paxnet-setup) |
| Usar o node | [Comandos no prompt](page:paxnet-visitor), [Convers](page:convers) |
| Ligar a outros nodes | [Vizinhos](page:paxnet-neighbours), [Parceiros do convers](page:convers-partners) |
| Adaptar os canais de rádio | [Canais e números de porta](page:paxnet-ports) |
| Operar uma BBS | [BBS integrada](page:paxnet-mailbox) |
| Integrar uma BBS | [BBS no node](page:paxnet-local) |
| Fazer a manutenção via rádio | [Sysop](page:paxnet-sysop) |
| Vigiar, bloquear, enviar beacons | [Funcionamento](page:paxnet-operation) |
