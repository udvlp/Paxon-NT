O packet radio transmite dados segundo o protocolo AX.25. Numa ligação, a camada 2 protege o percurso: a estação remota confirma cada
trama I e as tramas em falta são repetidas. Sem ligação são enviadas tramas UI, por exemplo em beacons e no APRS; estas não são
confirmadas.

![Do computador, através do rádio, até ao digipeater e à BBS](drawing:station)

## Indicativo {#licence}

Cada trama leva o indicativo do remetente. Também por [AXUDP](page:axudp) é necessário um indicativo válido, pois a estação remota pode
encaminhar a ligação para um canal de rádio.

A simples receção é possível sem indicativo introduzido; o [monitor](page:monitor) mostra todas as tramas no canal.

## Computador {#computer}

O Paxon funciona no Linux, no macOS a partir da versão 11 e no Windows a partir do Windows 7 SP1, e também num Raspberry Pi. Não é
necessária especial capacidade de cálculo, nem mesmo para o soundmodem. No Linux, a janela precisa de X11 ou Wayland.

## Acesso ao canal de rádio {#device}

*Placa de som*
:   O próprio Paxon modula e desmodula: AFSK a 300 e 1200 bit/s, FSK segundo G3RUH a 9600 bit/s. É necessária uma ligação de áudio
    com PTT, através de uma interface ou da placa de som USB do transcetor.

*TNC*
:   O modem e o HDLC estão no TNC. São suportados, entre outros, KISS, 6PACK e hostmode.

*IP*
:   O AXUDP transporta tramas AX.25 pela Internet ou pela HAMNET até um digipeater, sem rádio próprio.

Que tipo de dispositivo corresponde a que hardware está em [Escolha do dispositivo](page:choose-device).

## Estação remota {#other-station}

Para a primeira ligação precisa de um digipeater ou de uma BBS ao alcance, com a respetiva frequência, desvio e velocidade. Em 2 m é
habitual AFSK a 1200 bit/s, em 70 cm também FSK a 9600 bit/s.
