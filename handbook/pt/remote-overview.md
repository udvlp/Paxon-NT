Quem usa o Paxon num só computador não precisa desta parte.

O Paxon é composto por dois programas: o *core* (`paxon-core`) serve os dispositivos e as ligações, a *janela* (`paxon`) mostra-os e recebe
as entradas. Num só computador, a própria janela inicia o core. Na operação à distância, o core funciona no *computador do rádio* e a janela
noutro computador, nesta parte o *portátil*.

![O core no computador do rádio, a janela no portátil](drawing:remote)

## Distribuição {#where}

| Função | Local |
|---|---|
| Dispositivos, placa de som e PTT do soundmodem | computador do rádio |
| Indicativos, canais, textos, beacons, comandos remotos | computador do rádio |
| Ligações, texto das consolas, monitor | computador do rádio |
| Base de dados de estações, palavras-passe, verificação de assinaturas PGP | computador do rádio |
| Pasta de receção e ficheiros incompletos | computador do rádio |
| Servidores KISS e AGWPE | computador do rádio |
| Aspeto, idioma da interface, posições das janelas | portátil |
| Sons e notificações | portátil |
| Áreas de entrada, separadas para cada computador do rádio | portátil |
| Chaves PGP privadas, assinatura | portátil |
| Gravação do monitor para o Wireshark | portátil |

As caixas de diálogo são as mesmas da operação local. **Ferramentas › Definições** altera, portanto, as definições do computador do rádio,
exceto o aspeto, os sons e as notificações.

## Caminhos para o computador do rádio {#ways}

| Situação | Página |
|---|---|
| Os dois computadores na mesma rede ou diretamente acessíveis por VPN ou HAMNET | [Na rede local](page:lan) |
| Computador do rádio atrás de NAT, sem redireção de portas | [Através do relay](page:relay) |
| Computador sem o Paxon instalado, só com um browser | [A janela no browser](page:browser) |
| Computador do rádio sem ambiente gráfico | [Servidor e Raspberry Pi](page:server) |
| Relay sob administração própria | [Relay próprio](page:own-relay) |

A LAN e o relay não se excluem: um acesso com endereço e relay usa o endereço se este estiver acessível, caso contrário o relay.

## Requisitos {#needs}

- Paxon NT nos dois computadores, de preferência na mesma versão. Sobre diferenças, ver [Versões](page:manage-access#versions).
- O core funciona no computador do rádio, mesmo que aí ninguém tenha sessão iniciada nem haja uma janela aberta. O modo de funcionamento
  define-se segundo [Funcionamento sem janela](page:without-window).
- Uma chave própria para cada computador que acede.

Linux, macOS e Windows podem ser combinados livremente.

## Segurança {#security}

Por predefinição, o core só está acessível a partir do próprio computador. A abertura faz-se na caixa de diálogo
**Acessível a partir de outros computadores**.

- Cada ligação é cifrada de ponta a ponta com a chave do computador, também na LAN e através do relay.
- Após cinco tentativas falhadas, o core recusa o endereço em causa durante um minuto.
- Uma chave bloqueada perde imediatamente a validade.

::: warning
Uma chave dá acesso total: emitir com o seu indicativo, todas as definições e a leitura de qualquer ficheiro a que o core tenha acesso,
exceto os ficheiros de chaves. Não há acessos restritos.
:::
