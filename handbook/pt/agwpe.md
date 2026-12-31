Através do protocolo TCP do AGW Packet Engine, o Paxon usa os canais de rádio de outros programas. São transmitidas tramas AX.25 completas;
a camada 2 funciona no Paxon.

## Programas adequados {#hardware}

| Programa | Porta TCP |
|---|---|
| AGW Packet Engine e Packet Engine Pro | 8000 |
| SoundModem de UZ7HO | 8000, a ativar nas definições deste |
| Dire Wolf | 8000; é preferível o tipo de dispositivo [KISS sobre TCP](page:direwolf) |

Se um programa oferecer também KISS sobre TCP, é preferível o [KISS](page:direwolf#hardware).

O tipo de dispositivo ainda não foi experimentado com um servidor AGWPE real; os relatos de experiências são bem-vindos.

## Requisitos {#needs}

- um programa configurado com servidor AGWPE,
- o endereço e a porta TCP deste.

## Configurar {#setup}

1. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `AGWPE`.
2. Introduza **Host** e **Porta TCP**; `localhost` representa o próprio computador.
3. Escolha em **Porta de rádio do servidor** o canal de rádio, a começar em 1.
4. Clique em **OK** e depois em **Aplicar**.

## Definições {#settings}

| Definição | Significado |
|---|---|
| **Porta de rádio do servidor** | canal de rádio no outro programa; um dispositivo por canal |
| **Utilizador**, **Palavra-passe** | só se o servidor exigir início de sessão |

O TXDELAY e o acesso ao canal ajustam-se no outro programa.

::: warning
O utilizador e a palavra-passe são transmitidos sem cifra. Use-os apenas em redes de confiança e não para outros acessos.
:::

## Resolução de problemas {#trouble}

«O servidor não responde (verificar utilizador e palavra-passe)»
:   O início de sessão falta ou foi recusado.

«O servidor não tem a porta de rádio …»
:   A **Porta de rádio do servidor** é superior ao número de canais deste.

«Não é um servidor AGWPE (verificar a porta TCP)»
:   Na porta responde outro programa, muitas vezes o servidor KISS em 8001.

O dispositivo não fica pronto
:   O Paxon tenta de novo a cada 5 segundos, o estado indica o motivo. Verifique se o programa está a funcionar e se o servidor AGWPE está
    ativado. Noutro computador, a firewall tem de autorizar a porta.
