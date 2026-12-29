No hostmode WA8DED, a camada 2 funciona no TNC: é ele que estabelece as ligações, confirma e repete. O Paxon só troca com ele comandos e
dados úteis.

## Hostmode, 6PACK ou KISS {#or-kiss}

| | Hostmode | [6PACK](page:sixpack), [KISS](page:kiss) |
|---|---|---|
| Camada 2 | no TNC | no Paxon |
| ligações simultâneas | limitadas pelos canais do TNC | limitadas pelos canais no Paxon |
| parâmetros AX.25, AX.25 2.2 | consoante o firmware, através dos seus comandos | página [**AX.25**](page:ax25) do dispositivo |
| [Inspetor da ligação](page:ax25#inspector) | limitado | completo |

É preferível o 6PACK; caso contrário, o KISS. O «The Firmware» suporta hostmode e KISS; o 6PACK exige um [firmware
próprio](page:sixpack#hardware).

## Aparelhos adequados {#hardware}

| Aparelho | Nota |
|---|---|
| TNC2, por exemplo TNC2C e TNC2H | com «The Firmware» ou firmware WA8DED na EPROM |
| TNC3, por exemplo TNC3S | hostmode no firmware original |
| DR-9400, DR-7x00, PTC-II (SCS) | tipo de dispositivo próprio `SCS PACTOR/PR`, ver [PACTOR com modems SCS](page:pactor) |
| SCS Tracker e DSP TNC | por USB como porta série |

Estas indicações baseiam-se na documentação dos fabricantes; nem todos os aparelhos foram experimentados com o Paxon NT.

Não são adequados os TNC com um host mode próprio do fabricante, como Kantronics KPC-3 e KAM ou AEA PK-232. Use-os com
[KISS](page:kiss).

## Requisitos {#needs}

- TNC com hostmode WA8DED; o firmware TAPR do TNC2 não o suporta,
- porta série ou adaptador USB,
- a velocidade de terminal do TNC, habitualmente 9600 ou 38400.

## Configurar {#setup}

1. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `Hostmode`.
2. Escolha [**Porta**](page:devices#serial-ports) e **Velocidade**; estão predefinidos 38400 baud.
3. Clique em **OK** e depois em **Aplicar**.

O Paxon passa o TNC a hostmode e define os indicativos próprios nos canais deste. O estado muda de «A mudar para Hostmode» para **Pronto**.

## Inicialização {#init}

**Inicialização** contém os comandos enviados ao abrir, **Desinicialização** os enviados ao fechar; um comando por linha, sem `Esc` inicial.
Exemplos para «The Firmware»:

| Linha | Significado |
|---|---|
| `T 25` | TXDELAY 250 ms |
| `P 63` | persistência |
| `W 10` | slottime 100 ms |
| `O 4` | maxframe 4 |

O Paxon ignora os comandos com as iniciais `C`, `D`, `I`, `M`, `Q` e `Y`, pois gere ele próprio as ligações, os indicativos, o monitor e o
número de canais. As respostas do TNC estão no monitor.

## Verificar {#check}

O [monitor](page:monitor) só mostra o que o TNC comunica em hostmode. Consoante o firmware, faltam as tramas com uma camada 3 que não seja
texto.

## Resolução de problemas {#trouble}

«O TNC não responde»
:   Verifique a alimentação, o cabo e a velocidade; no TNC2, esta ajusta-se com interruptores DIP.

«A mudar para Hostmode» não desaparece
:   O firmware não conhece o hostmode ou o TNC ainda está em modo KISS. Desligue-o e volte a ligá-lo, ou use-o como dispositivo
    [KISS](page:kiss).

As ligações de entrada são recusadas apesar de haver canais livres no Paxon
:   Os canais do TNC estão ocupados; o firmware mais antigo tem muitas vezes só quatro.
