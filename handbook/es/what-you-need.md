El packet radio transmite datos con el protocolo AX.25. En una conexión, la capa 2 asegura el trayecto: la estación remota confirma cada
trama I y las tramas que faltan se repiten. Sin conexión se transmiten tramas UI, por ejemplo en balizas y APRS; estas no se confirman.

![Del ordenador, a través del equipo de radio, al digipeater y a la BBS](drawing:station)

## Indicativo {#licence}

Cada trama lleva el indicativo del remitente. También por [AXUDP](page:axudp) hace falta un indicativo válido, porque la estación remota
puede reenviar la conexión a un canal de radio.

Para solo recibir no hace falta introducir ningún indicativo; el [monitor](page:monitor) muestra todas las tramas del canal.

## Ordenador {#computer}

Paxon funciona en Linux, en macOS a partir de la versión 11 y en Windows a partir de Windows 7 SP1, también en una Raspberry Pi. No
necesita una potencia de cálculo especial, tampoco para el soundmodem. En Linux, la ventana requiere X11 o Wayland.

## Acceso al canal de radio {#device}

*Tarjeta de sonido*
:   Paxon modula y demodula por sí mismo: AFSK a 300 y 1200 bit/s, FSK según G3RUH a 9600 bit/s. Hace falta una conexión de audio con
    PTT, mediante una interfaz o la tarjeta de sonido USB del transceptor.

*TNC*
:   El módem y el HDLC están en el TNC. Se admiten, entre otros, 6PACK, KISS y el modo host.

*IP*
:   AXUDP lleva las tramas AX.25 por Internet o HAMNET hasta un digipeater, sin equipo de radio propio.

Qué tipo de dispositivo corresponde a cada hardware se indica en [Elegir el dispositivo](page:choose-device).

## Estación remota {#other-station}

Para la primera conexión necesitas un digipeater o una BBS a tu alcance, con su frecuencia, desplazamiento y velocidad. En 2 m lo
habitual es AFSK a 1200 bit/s; en 70 cm, también FSK a 9600 bit/s.
