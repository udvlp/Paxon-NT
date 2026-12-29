O SRP (Serial Ring Protocol de DL1GJI, designado SRPM no (X)NET) faz funcionar vários TNC, com um total de até 16 portas de rádio, em anel
numa só porta série. O acesso ao canal está nos TNC, a camada 2 no Paxon. Para um TNC isolado, o
[6PACK](page:sixpack) ou o [KISS](page:kiss) é a escolha mais simples.

## Aparelhos adequados {#hardware}

| Aparelho | Nota |
|---|---|
| TNC2, por exemplo TNC2C e TNC2H | com TRKISS na EPROM; sem modificação, no máximo 19200 baud |
| TNC3, por exemplo TNC3S | com TRKISS; uma porta de rádio por modem |
| SCS PTC-IIpro e DR-7800 | comutação com um modelo, ver abaixo |

## Requisitos {#needs}

- a mesma velocidade em todos os TNC,
- cablagem em anel: TXD do computador para o RXD do primeiro TNC, o TXD deste para o seguinte, o último de volta ao computador,
- porta série ou adaptador USB.

## Configurar {#setup}

1. Ligue os TNC em anel segundo o respetivo manual.
2. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `SRP`.
3. Escolha **Porta série** e **Velocidade**; estão predefinidos 19200 baud.
4. Introduza a **Porta do anel**. As portas de rádio estão numeradas pela ordem do anel, a partir de 0.
5. Para cada porta de rádio adicional, também para a segunda de um TNC3, crie um dispositivo na mesma porta série e clique em
   **Aplicar**. A velocidade e o handshake RTS/CTS são iguais para todos os dispositivos de uma porta série.

Os TNC da SCS têm primeiro de ser comutados: na página **Modo KISS**, escolha o **Modelo** e clique em **Inserir**, só num dos dispositivos
do anel. O Paxon envia as linhas enquanto o anel não responder; o último dispositivo a ser fechado volta a sair do modo. Com TNC com TRKISS,
isto não é necessário.

Assim que os TNC os comunicarem, o estado indica a versão e a velocidade do modem.

## Definições {#settings}

| Definição | Significado |
|---|---|
| **Porta do anel** | porta de rádio no anel, a partir de 0 |
| **TXDELAY**, **Persistência**, **Slottime**, **TXTAIL** | transmitidos ao TNC por porta de rádio |

## Resolução de problemas {#trouble}

«Não há porta … no anel»
:   O número entre parênteses indica quantas portas de rádio existem. A contagem começa em 0.

«O TNC não responde»
:   O anel está interrompido: verifique a alimentação e a cablagem de todos os TNC e as respetivas velocidades.

«… ocupada por outro dispositivo com outras definições»
:   Há dispositivos na mesma porta série com velocidades ou handshake RTS/CTS diferentes.
