Os modems USB da AATiS, o grupo de trabalho alemão para radioamadorismo e telecomunicações na escola, funcionam como dispositivos HID, sem
controlador e sem porta série. A camada 2 e o acesso ao canal funcionam no Paxon.

## Aparelhos adequados {#hardware}

| Aparelho | Modos |
|---|---|
| AATiS AS296 | 1200 baud AFSK, 4800 e 9600 baud FSK |
| AATiS AS607 | como o AS296 |

O transcetor PR430 tem um [tipo de dispositivo próprio](page:pr430).

## Requisitos {#needs}

- modem com cabo USB,
- ligação ao rádio; para 4800 e 9600 baud, uma tomada de dados com acesso direto ao discriminador e ao modulador.

## Configurar {#setup}

1. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `AATiS`.
2. **Modem** fica vazio se houver um só modem; caso contrário, escolha-o na lista.
3. Escolha o **Modo**.
4. Clique em **OK** e depois em **Aplicar**.

| Modo | Utilização |
|---|---|
| `1200` | AFSK, habitual em 2 m |
| `9600`, `4800` | FSK, habitual em 70 cm |
| `9600/1200`, `1200/9600` | operação por satélite com velocidades diferentes no uplink e no downlink |

O estado indica o modem, o modo e a versão do firmware.

## Permissão no Linux {#linux}

O acesso ao dispositivo HID exige uma regra udev. Os pacotes para Debian, Fedora e Arch instalam-na; com o `tar.gz` é preciso copiá-la à
mão e depois voltar a ligar o modem:

```
sudo cp 70-paxon-aatis.rules /etc/udev/rules.d/
```

## Resolução de problemas {#trouble}

O modem não é encontrado
:   Volte a ligá-lo. No Linux, verifique a [permissão](page:aatis#linux). Nenhum outro programa pode ter o modem aberto.

A estação remota não responde
:   Verifique a linha de PTT, a excursão e o TXDELAY; estão predefinidos 25, ou seja, 250 ms.

Sem receção
:   Abra o squelch e verifique o **Modo**.
