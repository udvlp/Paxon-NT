Em modo KISS, o TNC encarrega-se do modem, do HDLC e do acesso ao canal; a camada 2 funciona no Paxon. Quase todos os TNC suportam KISS,
incluindo os incorporados em alguns rádios.

::: since 4.0.4070
O tipo de dispositivo chama-se `KISS série`; até à versão 4.0.4069 era `KISS`.
:::

Se existir firmware 6PACK para o TNC, é preferível o [6PACK](page:sixpack): o TNC comunica então a DCD e o estado de emissão em tempo
real, e o Paxon deteta se ele responde.

## Aparelhos adequados {#hardware}

| Aparelho | Nota |
|---|---|
| TNC2 e clones, por exemplo TNC2C, TNC2H, PacComm Tiny-2, MFJ-1270 | comutação com um [modelo](page:kiss#kiss-mode) |
| Kantronics KPC-3, KPC-3 Plus, KPC-9612 | comutação com `INTFACE KISS` e `RESET` |
| TNC3S e TNC31S | com software KISS; com dois modems, um dispositivo para cada um com a sua **Porta KISS** |
| SCS PTC-II, Tracker e DR-7800 | comutação com `@K` |
| NinoTNC N9600A | sempre em modo KISS, 57600 baud por USB |
| Mobilinkd TNC3 e TNC4 | sempre em modo KISS, por USB |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710, TS-2000 | TNC incorporado, ver [Kenwood](page:kiss#kenwood) |

Estas indicações baseiam-se na documentação dos fabricantes; nem todos os aparelhos foram experimentados com o Paxon NT.

## Requisitos {#needs}

- TNC com modo KISS, ligado ao rádio,
- porta série ou adaptador USB,
- a velocidade de terminal do TNC.

## Configurar {#setup}

1. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `KISS série`.
2. Escolha [**Porta série**](page:devices#serial-ports) e **Velocidade**.
3. Se o TNC não arrancar em modo KISS, introduza os comandos de comutação na página **Modo KISS**, ver abaixo.
4. Clique em **OK** e depois em **Aplicar**.

## Comutação para o modo KISS {#kiss-mode}

Ao abrir o dispositivo, o Paxon pode enviar comandos ao interpretador de comandos do TNC, e de novo quando o TNC a ele regressar:

![A página «Modo KISS» com o modelo para um TNC2](scene:kiss-mode)

1. Escolha um **Modelo**, por exemplo «TNC2 (TAPR)» ou «TNC2 (TheFirmware)».
2. **Inserir** coloca os respetivos comandos em **Linhas antes da operação**. Podem ser alterados e completados, um comando por linha.
3. **Sair do KISS ao fechar** repõe no fim o TNC no modo anterior.

## Rádios Kenwood {#kenwood}

Os TH-D72, TH-D74, TH-D75 e TM-D710 têm um TNC incorporado, que aparece como porta série.

1. Crie um dispositivo `KISS série` com esta porta.
2. Na página **Modo KISS**, escolha o modelo do rádio.
3. Ajuste **Banda de dados** e **Velocidade rádio (bit/s)** (1200 ou 9600) e clique em **Inserir**.
4. Clique em **OK** e depois em **Aplicar**.

A frequência ajusta-se no rádio, na banda de dados. Os modelos foram feitos segundo os manuais da Kenwood e ainda não foram experimentados
nos aparelhos; os relatos de experiências são bem-vindos.

::: since 4.0.4074
Há também um modelo para o TNC incorporado do TS-2000. A banda de dados e o próprio TNC ajustam-se no rádio:

| Menu | Ajuste |
|---|---|
| 46 | banda de dados: MAIN ou SUB |
| 47 | velocidade rádio: 1200 ou 9600, como no modelo |
| 55 | ON liga o TNC, o visor mostra «PKT» |
| 56 | velocidade da tomada COM, como **Velocidade (baud)** no Paxon |

Enquanto o menu 55 estiver em ON, nenhum outro programa pode comandar o rádio pela tomada COM.
:::

## Definições {#settings}

| Definição | Significado |
|---|---|
| **Porta KISS** | porta de rádio em TNC com vários modems, caso contrário 0; um dispositivo por porta |
| **Soma de verificação KISS** | protege o percurso série: uma trama aí danificada é descartada e repetida pela camada 2; o TNC tem de suportar o mesmo método (SMACK, ou RMNC como no FlexNet) |
| **TXDELAY** | tempo após a comutação, em unidades de 10 ms; 25 são 250 ms |
| **Enviar parâmetros ao TNC** | transmite ao TNC o TXDELAY, a persistência e o slottime; desmarcado, valem os valores do próprio TNC |
| **Handshake RTS/CTS** | controlo de fluxo por hardware, só se o TNC o suportar |

::: since 4.0.4065
**O TNC comunica o fim da emissão (ACKMODE)** faz com que o TNC confirme cada trama logo que esta tenha sido emitida. O T1 só começa então
nesse momento, mesmo que o TNC espere muito tempo por um canal livre; sem ACKMODE, o Paxon estima-o a partir do comprimento e da
velocidade rádio. O TNC tem de suportar ACKMODE, como o NinoTNC. Se as confirmações não chegarem, o Paxon volta a emitir sem ACKMODE. Não
é possível em conjunto com uma soma de verificação KISS. A função ainda não foi experimentada com um TNC.
:::

## Resolução de problemas {#trouble}

«Erro» com o nome da porta
:   A porta falta, está ocupada por outro programa ou, no Linux, falta a [permissão](page:devices#serial-ports).

**Pronto**, mas sem receção
:   O KISS não tem retorno, pelo que o Paxon não consegue detetar um TNC mudo. Verifique a velocidade e o modo KISS. Se o indicador de DCD
    do TNC não reagir, a causa está no squelch, no nível de áudio ou no cabo.

O emissor não é comutado
:   Verifique a linha de PTT. Com a DCD permanentemente ativa, o TNC não emite.
