Um *dispositivo* integra um canal de rádio ou uma estação remota na rede. Esta página descreve o que se aplica a todos os tipos de
dispositivo; a escolha do tipo está em [Escolha do dispositivo](page:choose-device).

![A lista de dispositivos: dois dispositivos estão prontos, um tem um erro](scene:devices)

## Criar dispositivos {#add}

1. Escolha **Ferramentas › Definições › Dispositivos** e clique em **Adicionar** (o sinal mais).
2. Escolha o tipo de dispositivo.
3. Ajuste as propriedades e confirme com **OK**.
4. Clique em **Aplicar**. Só agora o Paxon abre o dispositivo; o resultado está na coluna **Estado**.

**Propriedades** volta a abrir as definições. Desmarcado, um dispositivo continua na lista, mas está desligado.

::: since 4.0.4074
TXDELAY, persistência, slottime, full duplex e os parâmetros da página **AX.25** valem a partir de **Aplicar**; as ligações existentes
mantêm-se. No soundmodem, isto vale também para o **Nível de transmissão** e o realce de 2200 Hz. Um modem AATiS e um TNC com IPKISS são
abertos de novo para TXDELAY, persistência e slottime, e as suas ligações terminam.

Nenhum dispositivo tem já um campo para TXTAIL; a espera após a última trama é sempre 0. Um TNC sabe por si quando saiu o último bit; o
soundmodem liberta o PTT assim que a placa de som tiver reproduzido tudo.
:::

## Estado {#status}

| Estado | Significado |
|---|---|
| **Pronto** | dispositivo aberto |
| **Erro** | com indicação da causa, ver [Resolução de problemas](page:help#devices) |
| **Desativado** | não está marcado |
| **Inativo** | acabado de criar, ainda não aberto com **Aplicar** |

O símbolo da antena, à direita na barra de menus, resume o estado e abre esta página.

**Pronto** refere-se à interface com o dispositivo, não ao percurso de rádio. Com KISS e AXUDP, o Paxon não dá por um parceiro mudo, pois
nenhum dos protocolos prevê qualquer retorno.

## Verificar {#check}

::: since 4.0.4066
**Verificar** mostra o que o Paxon consegue constatar sobre o dispositivo escolhido sem emitir, e mantém-no atualizado. Por baixo da lista
está o que fazer quanto ao ponto escolhido. O dispositivo é verificado tal como foi ajustado pela última vez com **Aplicar**.

![Verificação de um soundmodem cuja gravação está saturada](scene:port-check)

| Ponto | O que é verificado |
|---|---|
| **Dispositivo** | se a interface, a placa de som ou a ligação de rede está aberta |
| **TNC** | se o TNC responde; com KISS e IPKISS só uma trama recebida o mostra |
| **Nível** | com o soundmodem, se a última trama tinha pelo menos -30 dB e a gravação não está nem em silêncio nem saturada |
| **Canal** | se o canal está ocupado sem pausa há pelo menos 3 minutos |
| **Danificadas** | com o soundmodem, a percentagem de tramas danificadas, no máximo 20 %; a partir de 20 tramas |
| **Ouvido** | o número de estações na última hora |
| **Duração** | se Maxframe tramas de 256 bytes demoram no máximo 10 s, mas mais do que TXDELAY |

**em aberto** significa que o ponto (ainda) não pode ser avaliado.

Os dispositivos não comunicam se o PTT comuta. A resposta a um ping mostra-o: introduza uma estação e clique em **Enviar ping**. O Paxon
envia então uma trama TEST, ver [Ping](page:heard-follow#ping). Os TNC em Hostmode e o PC/FlexNet não o conseguem fazer.
:::

## Nome {#name}

Cada dispositivo pode receber um **Nome** nas suas propriedades, por exemplo «70 cm» ou o indicativo do digipeater. Aparece na lista a
seguir ao estado e, na caixa de diálogo **Ligar**, em vez da porta série ou do endereço; em hostmode e com PC/FlexNet, segue-se ao nome do
canal de rádio. Um novo nome é válido a partir de **Aplicar**; as ligações existentes mantêm-se.

## Ordem {#order}

Os botões de seta alteram a ordem. Esta determina a disposição na caixa de diálogo **Ligar** e o número do dispositivo no
monitor, a começar em `0`, desde que o canal de rádio não tenha outro [número de porta](page:paxnet-ports#numbers).

::: since 4.0.4070
Um dispositivo também pode ser arrastado com o rato para outro lugar da lista. `Esc` cancela o arrastamento.
:::

## Vários dispositivos {#several}

São possíveis até 32 dispositivos. Podem partilhar:

- vários dispositivos AXUDP uma porta UDP local, com estações remotas diferentes,
- vários dispositivos KISS, 6PACK ou SRP uma porta série, com números diferentes, mas a mesma velocidade e o mesmo handshake RTS/CTS,
- vários soundmodems uma [placa de som](page:soundmodem#shared), por exemplo dois rádios nos canais esquerdo e direito, ou 1200 e
  9600 bit/s num só.

Outros programas não podem usar ao mesmo tempo uma porta série aberta pelo Paxon. Para eles, o Paxon disponibiliza um
[servidor KISS e um servidor AGWPE](page:other-programs).

::: since 4.0.4074
Se dois dispositivos ouvirem o mesmo canal de rádio, por exemplo um soundmodem e o TNC de um rádio portátil, só um deles responde. Uma ligação
fica no dispositivo que a aceitou; o outro escuta. Se o primeiro deixar de ouvir a estação remota, o outro aceita o terceiro pedido de ligação
desta. O Paxon reconhece o canal comum por ambos receberem as mesmas tramas; não há nada a ajustar. Excetuam-se os dispositivos com camada 2
própria (hostmode, FlexNet), pois respondem por si.
:::

## Portas série {#serial-ports}

As propriedades listam as portas existentes. Para encontrar um adaptador USB, compare a lista antes e depois de o ligar.

::: since 4.0.4074
Um dispositivo ligado com as propriedades abertas aparece por si na lista ao fim de alguns segundos, incluindo placas de som, chips de som para
o PTT e os modems AATiS.
:::

| Sistema | Exemplo |
|---|---|
| Linux | `/dev/ttyUSB0`, `/dev/ttyACM0` |
| macOS | `/dev/cu.usbserial-1420` |
| Windows | `COM3` |

No Linux, o utilizador tem de pertencer ao grupo `dialout` (Arch Linux: `uucp`). A alteração vale a partir do próximo início de sessão:

```
sudo usermod -aG dialout $USER
```

## Parâmetros AX.25 {#ax25}

Nos dispositivos cuja camada 2 funciona no Paxon, as propriedades contêm a página **AX.25**. Os parâmetros e o seu efeito estão descritos em
[AX.25 e inspetor da ligação](page:ax25).

## Calibrar {#calibrate}

**Calibrar** envia durante um minuto, ou até **Terminar**, um sinal de teste para ajustar o desvio. Está disponível com
[6PACK](page:sixpack#calibrate), SRP e PR430, quando o dispositivo está a funcionar. No soundmodem, o
[sinal de teste](page:soundmodem#test-signals) pode ser escolhido.

## Extensões {#extensions}

::: since 4.0.4067
Uma *extensão* acrescenta um modem que não faz parte do Paxon. É uma pasta com um programa para cada sistema operativo:

1. Crie a pasta `extensions` na [pasta das definições](page:reference#files), se ainda não existir.
2. Copie para lá a pasta da extensão e volte a abrir **Ferramentas › Definições**.
3. A extensão aparece agora com o seu nome em **Adicionar**. As suas próprias definições estão na primeira página das propriedades.

O programa corre com as permissões do Paxon. Use apenas extensões de origem fiável.

Uma [cópia de segurança](page:backup) não contém extensões.
:::

## Remover dispositivos {#remove}

**Remover** (a cruz) elimina o dispositivo escolhido. As ligações através dele terminam com **Aplicar**.
