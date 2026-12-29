::: since 4.0.4068
Um modem PACTOR da SCS leva o Paxon à onda curta: PACTOR e packet são dois canais de rádio de um só aparelho. O Paxon reconhece por si o tipo
do modem e acede-lhe pela porta série, por USB ou pela rede.
:::

## Aparelhos adequados {#hardware}

| Aparelho | Canais de rádio |
|---|---|
| DR-9400 | `DR-9400 Packet` e `DR-9400 PACTOR`; também pela rede |
| DR-7000, DR-7400, DR-7800 | uma porta packet e uma porta PACTOR |
| PTC-II, PTC-IIpro, PTC-IIe, PTC-IIex, PTC-IIusb | PACTOR e as portas packet dos modems integrados |

Estas indicações baseiam-se na documentação do fabricante; os modems DR ainda não foram experimentados com o Paxon NT. O Tracker e o DSP TNC não
têm PACTOR; use-os com [KISS](page:kiss) ou em [hostmode](page:hostmode).

## Requisitos {#needs}

- modem com hostmode WA8DED no firmware, tal como a SCS o fornece,
- porta série, USB ou, no DR-9400, uma ligação de rede,
- a velocidade para a qual o modem está configurado.

## Configurar {#setup}

![As propriedades de um modem PACTOR](scene:pactor)

1. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `SCS PACTOR/PR`.
2. Em **Porta**, escolha a [porta série](page:devices#serial-ports) ou introduza o endereço do DR-9400 com a porta 3000, por exemplo
   `pxdragon-lan:3000`, por Wi-Fi `pxdragon-wlan:3000`.
3. Numa ligação série, escolha a **Velocidade (baud)**; estão predefinidos 38400 baud.
4. Clique em **OK** e depois em **Aplicar**.

Quando o modem está **Pronto**, a janela indica os seus canais de rádio com o tipo reconhecido. Um modem já configurado como `Hostmode` continua a
funcionar sem alterações; também ao mudar para `SCS PACTOR/PR` se mantêm os identificadores dos seus canais de rádio.

## Definições {#settings}

| Definição | Significado |
|---|---|
| **Modulação (packet)** | `R300` e `R600` são Robust Packet em onda curta, `1200` AFSK, `9600` FSK; **sem alteração** mantém a definição do modem |
| **TXDELAY (packet, ms)** | atraso após comutar para emissão, até 30000 ms; 0 mantém a definição do modem |
| **Mostrar as ligações PACTOR de outras estações** | modo Listen no canal PACTOR |
| **Inicialização**, **Desinicialização** | outros comandos do hostmode, ver [TNC em hostmode](page:hostmode#init) |

O Paxon só ajusta a modulação e o TXDELAY nos modems DR. No PTC-II, os respetivos comandos ficam na **Inicialização**. Também aí o DR-9400 espera
os tempos em milissegundos.

## Ligar {#connect}

Na janela **Ligar**, escolha o canal de rádio para PACTOR ou para packet. Durante uma ligação PACTOR, dois comandos controlam o sentido da
emissão:

| Comando | Tecla | Efeito |
|---|---|---|
| **Ligação › Pactor › ChangeOver** | `Ctrl+Y` | cede a emissão assim que tudo estiver enviado |
| **Ligação › Pactor › BreakIn** | `Ctrl+B` | toma a emissão à outra estação |

## Resolução de problemas {#trouble}

«O TNC não responde»
:   Verifique a alimentação, o cabo e a **Velocidade (baud)**, na rede o endereço e a porta. Nenhum outro programa pode estar a ocupar o modem.

Outro programa deixa de reconhecer o modem DR
:   Ao abrir, o Paxon desativa a compatibilidade com o PTC-II (`PTCC 0`), para que o modem indique o seu tipo; programas como o AirMail
    precisam dela. Não fica guardado: desligue e volte a ligar o modem, ou introduza `PTCC 1` em modo de terminal.

Não se estabelece nenhuma ligação em PACTOR
:   Verifique a frequência, a banda lateral e o nível de áudio no transcetor; o Paxon não os ajusta.
