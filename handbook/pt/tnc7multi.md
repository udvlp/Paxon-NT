::: since 4.0.4062
Na posição para FlexNet, o TNC7multi da IfD Güttner fala um protocolo próprio. O Paxon executa nele a camada 2 e o acesso ao canal e ajusta o
modem do TNC, sem o controlador `TncLink.dll` e em qualquer sistema.
:::

## Aparelhos adequados {#hardware}

| Aparelho | Nota |
|---|---|
| TNC7multi | 1200 baud AFSK e 9600 baud FSK, com um modem adicional até 115200 baud; USB e RS232 |

Este tipo de dispositivo foi escrito a partir do controlador do fabricante e ainda não foi experimentado com o TNC; agradecemos comentários.
Nas posições `1k2`, `9k6` e `3` a `7`, o TNC7multi trabalha em [KISS](page:kiss) com a soma de verificação SMACK; na posição `2`, em
[hostmode](page:hostmode).

## Requisitos {#needs}

- comutador do TNC na posição `1`,
- cabo USB ou porta série,
- acima de 9600 baud, um modem adicional e TOS 1.16 ou posterior.

## Configurar {#setup}

![As propriedades de um TNC7multi](scene:tnc7multi)

1. Coloque o comutador do TNC em `1`.
2. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `TNC7multi`.
3. Escolha a [**Porta série**](page:devices#serial-ports) e a **Velocidade (baud)**, ver abaixo.
4. Escolha a **Velocidade rádio (bit/s)** e introduza a **Modulação (mVpp)** de que o seu transcetor precisa.
5. Clique em **OK** e depois em **Aplicar**.

| Ligação | Velocidade de fábrica |
|---|---|
| USB, TOS 1.22 | 460800 |
| USB, TOS anterior | 115200 |
| RS232 | 38400 |

## Definições {#settings}

| Definição | Significado |
|---|---|
| **Velocidade (baud)** | entre o computador e o TNC; pelo menos o quádruplo da velocidade rádio |
| **Velocidade rádio (bit/s)** | 1200 é AFSK, 9600 FSK; velocidades superiores exigem o modem adicional |
| **Modulação (mVpp)** | tensão de saída do modem, de 100 a 2200 mV; determina o desvio |
| **TxFIR (0-15)** | número do filtro de emissão; o valor predefinido é 0 |
| **TXDELAY** | tempo após a comutação para emissão em unidades de 10 ms, no máximo 51 |
| **RxMuteD (ms)** | silencia o recetor depois da emissão; um valor mais alto ajuda se o transcetor produzir perturbações após a comutação |
| **Full duplex** | emite sem esperar por um canal livre |

O Paxon transfere as definições ao abrir a porta e de novo quando o TNC já não as tem depois de ser ligado. O LED CON acende na receção, STA
na emissão.

## Resolução de problemas {#trouble}

«O TNC não responde»
:   O comutador não está em `1` ou a **Velocidade (baud)** não é a da ligação.

«Erro» com o nome da porta
:   A porta falta, está ocupada por outro programa ou, no Linux, falta a [permissão](page:devices#serial-ports).

O transcetor não emite embora o LED PTT acenda
:   Verifique a linha de PTT e reduza a modulação; com uma tensão demasiado alta, alguns transcetores não emitem.
