Este tipo de dispositivo liga o Paxon, por KISS sobre TCP, ao Dire Wolf ou a outro modem por software, neste ou noutro computador. A
camada 2 funciona no Paxon.

::: since 4.0.4070
O tipo de dispositivo chama-se `KISS sobre TCP`; até à versão 4.0.4069 era `Direwolf`.
:::

Só para usar uma placa de som, o Dire Wolf não é necessário; para isso o Paxon tem um [soundmodem](page:soundmodem) próprio.

## Programas adequados {#hardware}

| Programa | Porta TCP |
|---|---|
| Dire Wolf | 8001 |
| SoundModem de UZ7HO | 8100, a ativar nas definições deste |
| QtSoundModem | segundo as definições deste |
| `ser2net` com um TNC KISS | segundo a configuração deste |

O tipo de dispositivo foi desenvolvido para o Dire Wolf. Com os próprios programas indicados ainda não foi experimentado.

## Requisitos {#needs}

- um modem por software configurado,
- endereço e porta TCP do respetivo servidor KISS.

## Configurar {#setup}

![As propriedades de um dispositivo para KISS sobre TCP](scene:direwolf)

1. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `KISS sobre TCP`.
2. Introduza o endereço ou o nome em **Host**; `localhost` representa o próprio computador.
3. **Porta KISS** escolhe o canal de rádio do programa, a começar em 0.
4. Clique em **OK** e depois em **Aplicar**.

A partir do Dire Wolf 1.7, o estado indica a versão deste. Se o servidor não estiver acessível, o Paxon repete a tentativa de ligação de
cinco em cinco segundos.

## Iniciar o Dire Wolf automaticamente {#start}

1. Ative **Iniciar o Direwolf se não correr neste computador**.
2. Introduza em **Programa** o caminho completo, se o `direwolf` não estiver no caminho de procura.
3. Indique em **Ficheiro de configuração** o `direwolf.conf`.

No Windows, o Dire Wolf funciona numa janela de consola própria. Continua a funcionar depois de o Paxon terminar. Após uma falha, o Paxon
volta a iniciá-lo, no máximo uma vez por minuto.

## Definições {#settings}

| Definição | Significado |
|---|---|
| **Enviar parâmetros ao TNC** | transmite o TXDELAY, a persistência e o slottime; desmarcado, valem os valores do `direwolf.conf` |
| **TXDELAY** | tempo após a comutação, em unidades de 10 ms; 30 são 300 ms |

## Resolução de problemas {#trouble}

O dispositivo não fica pronto
:   Verifique se o programa está a funcionar e se a porta está certa; no Dire Wolf está em `direwolf.conf`, em `KISSPORT`. Noutro
    computador, a firewall tem de a autorizar.

O Dire Wolf não arranca
:   Verifique o caminho do programa e inicie o Dire Wolf com o mesmo ficheiro de configuração num terminal, para ver a mensagem de erro.

O emissor não é comutado
:   O PTT é controlado pelo Dire Wolf; verifique a linha `PTT` em `direwolf.conf`.
