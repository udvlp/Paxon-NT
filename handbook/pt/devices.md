Um *dispositivo* integra um canal de rádio ou uma estação remota na rede. Esta página descreve o que se aplica a todos os tipos de
dispositivo; a escolha do tipo está em [Escolha do dispositivo](page:choose-device).

![A lista de dispositivos: dois dispositivos estão prontos, um tem um erro](scene:devices)

## Criar dispositivos {#add}

1. Escolha **Ferramentas › Definições › Dispositivos** e clique em **Adicionar** (sinal mais verde por baixo da lista).
2. Escolha o tipo de dispositivo.
3. Ajuste as propriedades e confirme com **OK**.
4. Clique em **Aplicar**. Só agora o Paxon abre o dispositivo; o resultado está na coluna **Estado**.

**Propriedades** volta a abrir as definições. Desmarcado, um dispositivo continua na lista, mas está desligado.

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

## Nome {#name}

Cada dispositivo pode receber um **Nome** nas suas propriedades, por exemplo «70 cm» ou o indicativo do digipeater. Aparece na lista a
seguir ao estado e, na caixa de diálogo **Ligar**, em vez da porta série ou do endereço; em hostmode e com PC/FlexNet, segue-se ao nome do
canal de rádio. Um novo nome é válido a partir de **Aplicar**; as ligações existentes mantêm-se.

## Ordem {#order}

Os botões de seta por baixo da lista alteram a ordem. Esta determina a disposição na caixa de diálogo **Ligar** e o número do dispositivo no
monitor, a começar em `0`, desde que o canal de rádio não tenha outro [número de porta](page:paxnet-ports#numbers).

## Vários dispositivos {#several}

São possíveis até 32 dispositivos. Podem partilhar:

- vários dispositivos AXUDP uma porta UDP local, com estações remotas diferentes,
- vários dispositivos KISS, 6PACK ou SRP uma porta série, com números diferentes, mas a mesma velocidade e o mesmo handshake RTS/CTS,
- vários soundmodems uma [placa de som](page:soundmodem#shared), por exemplo dois rádios nos canais esquerdo e direito, ou 1200 e
  9600 bit/s num só.

Outros programas não podem usar ao mesmo tempo uma porta série aberta pelo Paxon. Para eles, o Paxon disponibiliza um
[servidor KISS e um servidor AGWPE](page:other-programs).

## Portas série {#serial-ports}

As propriedades listam as portas existentes. Para encontrar um adaptador USB, compare a lista antes e depois de o ligar.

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

## Remover dispositivos {#remove}

**Remover** (cruz vermelha) elimina o dispositivo escolhido. As ligações através dele terminam com **Aplicar**.
