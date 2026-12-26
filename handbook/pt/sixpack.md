Além das tramas, o 6PACK transmite em tempo real a DCD e o estado de emissão do TNC. Por isso, é o Paxon que controla o acesso ao canal, e
podem funcionar até sete TNC em anel numa só porta série. O Paxon comporta-se como o controlador `6pack.dll` do FlexNet.

## Aparelhos adequados {#hardware}

| Aparelho | Nota |
|---|---|
| TNC2, por exemplo TNC2C e TNC2H | com a EPROM `6pack.bin` do grupo FlexNet |
| TNC3S | com firmware 6PACK; os dois modems são dois dispositivos no Paxon. Experimentado desta forma. |
| Quansheng UV-K5 V3 | com firmware 6PACK; com [`PR430`](page:pr430#uv-k5), o Paxon controla também a frequência |

Para o PR430 há um [tipo de dispositivo próprio](page:pr430).

## Requisitos {#needs}

- um ou mais TNC com firmware 6PACK,
- porta série ou adaptador USB,
- a mesma velocidade em todos os TNC.

Um TNC isolado liga-se como habitualmente. No *anel*, o TXD do computador vai para o RXD do primeiro TNC, o TXD deste para o seguinte e o
último volta ao computador; os pormenores constam do manual dos TNC.

## Configurar {#setup}

1. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `6PACK`.
2. Escolha **Porta série** e **Velocidade**.
3. Introduza o **Número do TNC**: 0 para o primeiro ou único TNC.
4. Clique em **OK**.
5. Para cada TNC adicional, crie um dispositivo com a mesma porta série e velocidade e com o número seguinte.
6. Clique em **Aplicar**.

## Definições {#settings}

| Definição | Significado |
|---|---|
| **Número do TNC** | posição no anel, 0 a 6 |
| **TXDELAY** | tempo após a comutação, em unidades de 10 ms; 25 são 250 ms |
| **Persistência**, **Slottime** | acesso ao canal por p-persistência, habitualmente 63 e 10 (100 ms) |
| **Full duplex** | emite sem atender à DCD; só com frequências de emissão e receção separadas |

## Calibrar {#calibrate}

**Calibrar** em **Ferramentas › Definições › Dispositivos** faz o TNC enviar um sinal de teste para ajustar a excursão: quatro emissões de
cerca de 15 segundos cada no espaço de um minuto, terminadas antes com **Terminar**.

::: tip
Use para isso uma carga fictícia ou uma frequência livre.
:::

## Verificar {#check}

Ao contrário do KISS, os TNC respondem na inicialização. O estado **Pronto** confirma, por isso, também que o TNC responde.

## Resolução de problemas {#trouble}

«O TNC não responde»
:   Verifique a alimentação, a cablagem, a velocidade e o firmware. No anel, um único TNC avariado interrompe a comunicação com todos.

«… ocupada por outro dispositivo com outras definições»
:   Há dispositivos na mesma porta série com velocidades ou handshake RTS/CTS diferentes.

A receção funciona, o emissor não é comutado
:   O TNC comunica DCD permanentemente. Em modems com deteção de portadora simples, o squelch tem de estar fechado.
