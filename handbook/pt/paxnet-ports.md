A página **Canais** em **Ferramentas › PaxNet** define onde o node trabalha e o que é permitido em cada canal.

![Os canais do PaxNet com números de porta e propriedades](scene:paxnet-channels)

## Números de porta {#numbers}

Os utilizadores, o sysop e as linhas das definições designam um canal pelo seu número, 0 a 99. Por predefinição, é a posição na lista de
dispositivos, contada a partir de 0. Se alterar um **Número da porta** na caixa de diálogo, o Paxon adapta as linhas dos vizinhos, dos
caminhos de procura e da lista de bloqueio.

São habituais números baixos para os canais de utilizadores. Aparecem em `PARMS` e devem constar do texto para `INFO`. O
[monitor](page:monitor#line) mostra o mesmo número.

::: since 4.0.4067
Um número a seguir ao node no caminho de uma trama UI também designa o canal: com o caminho `DB0XYZ 2`, a trama sai pela porta 2. O PaxNet
retira o número do caminho.
:::

## Propriedades {#properties}

A caixa na lista liga o PaxNet no canal. Para o canal selecionado vale:

| Definição | Efeito |
|---|---|
| **Os utilizadores podem ligar-se** | desmarcado: só vizinhos e o que chega através deles; para percursos de link |
| **Reservado ao PaxNet, não ao Paxon** | o terminal não aceita aí connects e não propõe o canal ao ligar |
| **Encontrar por si os vizinhos FlexNet** | ver [FlexNet](page:paxnet-neighbours#flexnet) |
| **NET/ROM: enviar e aceitar NODES** | ver [NET/ROM](page:paxnet-neighbours#netrom) |
| **Mestre DAMA** | o PaxNet faz o polling dos utilizadores do canal |

Sem **Reservado ao PaxNet, não ao Paxon**, o terminal e o node partilham o canal; os indicativos decidem quem recebe um connect.

## TNC em hostmode e PC/FlexNet {#access}

::: since 4.0.4066
Nos canais destes dispositivos o PaxNet oferece só acesso: as estações ligam-se aí ao node e, a partir do prompt, alcançam-se as estações do
canal. Os canais aparecem na lista assim que o dispositivo funciona, estão desligados e têm a propriedade **só acesso**.

| | Nestes canais |
|---|---|
| possível | connects ao prompt, a destinos e vizinhos noutros canais, a estações do canal, estações ouvidas, beacons |
| não possível | vizinhos, digipeating, `FIND`, `PING`, mestre DAMA |

- Cada indicativo do PaxNet ocupa um canal do TNC em hostmode, a seguir aos do Paxon. Não configure mais SSID do que os canais livres do TNC.
- Para fora, o PaxNet chama com o indicativo do utilizador e o SSID invertido: `DL1ABC-1` passa a `DL1ABC-14`.
- As ligações por estes canais terminam quando o core reinicia.
- O `PC/FlexNet` e o PaxNet precisam de indicativos diferentes.
- Se o TNC suportar [6PACK](page:sixpack) ou [KISS](page:kiss), configure-o antes assim: estes limites deixam então de existir.

A função ainda não foi experimentada com um TNC nem com o `PC/FlexNet`.
:::

## Acesso pela Internet {#internet}

Os utilizadores de qualquer endereço chegam ao PaxNet pelo dispositivo [AXUDP acesso de utilizadores](page:axudp-users) sem estarem aí
introduzidos. Os indicativos não são verificados neste canal. Por isso, não o use para links: os vizinhos têm um dispositivo
[AXUDP](page:axudp) próprio.

## Início de sessão no acesso de utilizadores AXUDP {#login}

::: since 4.0.4074
Nas propriedades do dispositivo [AXUDP acesso de utilizadores](page:axudp-users), página **Início de sessão**, pode exigir que as estações
iniciem sessão primeiro no [PaxNet](page:paxnet-overview). Até lá, o acesso só aceita de uma estação ligações ao próprio PaxNet, e aí ela só
tem o prompt: sem ligações para além dele, sem digipeating, sem convers, sem BBS.

1. Ponha a porta em serviço no PaxNet, ver [Propriedades](page:paxnet-ports#properties).
2. Ative **As estações iniciam sessão no PaxNet com LOGIN**.
3. Em **Admitidos**, introduza em cada linha um indicativo sem SSID e, a seguir, a sua palavra-passe, com pelo menos 20 caracteres. Vale para
   todos os SSID.
4. Dê a cada utilizador a sua palavra-passe por uma via confidencial, não por rádio nem pelo acesso.

O utilizador liga-se ao PaxNet, introduz [`LOGIN`](page:paxnet-visitor#others) e responde ao pedido de cinco posições da sua palavra-passe.

- A sessão vale para todos os SSID do indicativo nesse endereço, também depois de desligar e para outras ligações. Termina com outro
  endereço, após uma hora sem sinal de vida e quando retirar o indicativo. Um keepalive mantém-na.
- Após três respostas erradas, o indicativo fica bloqueado durante 60 minutos.
- Às estações sem sessão iniciada, o acesso só envia o que lhes é destinado, nenhum beacon.
- Também o sysop inicia sessão aqui primeiro com `LOGIN` e depois com `SYSOP`.
- Os nodes vizinhos não podem iniciar sessão. Precisam de um dispositivo [AXUDP](page:axudp) com endereço fixo.

O AXUDP continua sem cifra: cada início de sessão revela cinco caracteres da palavra-passe, e quem falsificar o endereço de um utilizador com
sessão iniciada pode enviar em nome dele. Use palavras-passe longas e aleatórias e mude-as de vez em quando.
:::

## DAMA {#dama}

Como mestre DAMA, o PaxNet interroga à vez as estações ligadas, que só emitem quando solicitadas. Isto evita colisões em canais onde os
utilizadores não se ouvem uns aos outros.

- As estações com dados são interrogadas mais vezes, as inativas só a cada 10 segundos.
- A cada 30 segundos, o mestre deixa uma pausa para novos connects.
- Num canal só pode trabalhar um mestre. Nos percursos de link, o DAMA fica desligado.

O utilizador não precisa de ligar o DAMA no Paxon; o seu terminal reconhece o mestre pelas tramas deste.

::: more
A função está experimentada com o (X)NET como slave, mas ainda não com um TNC num canal de rádio.
:::

## Vários canais num mesmo emissor {#shared}

Os canais que partilham um emissor ou uma antena não podem emitir ao mesmo tempo. Em **Canais num mesmo emissor, por linha** introduz-se,
por emissor, uma linha com os números das portas e a velocidade via rádio:

```
1 2 9600
```

Os canais emitem então à vez. O Paxon calcula o tempo de emissão a partir do comprimento e da velocidade; sem indicação valem 1200 bit/s. Os
soundmodems no mesmo rádio já se coordenam por si.

## Parâmetros de emissão {#tx}

O TX-Delay, a persistência e o slottime pertencem ao dispositivo e estão em **Ferramentas › Definições › Dispositivos**. O sysop pode
alterar o TX-Delay também [via rádio](page:paxnet-sysop#commands).
