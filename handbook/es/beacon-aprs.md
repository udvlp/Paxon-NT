Las balizas se transmiten como tramas UI, una sola vez o periódicamente, como texto o como posición APRS.

## Baliza de texto {#text}

1. Elige **Conexión › Baliza** y, en la lista de balizas, **Nueva**.
2. Elige en **Canal** el canal de radio y, debajo, el indicativo.
3. Deja el tipo en **Texto** y escribe el texto.
4. **Enviar** transmite la baliza una vez.

**Destino y digipeaters** contiene el destino, por defecto `BEACON`, y detrás, si hace falta, la ruta de digipeaters como al
[conectar](page:connecting#path).

## Posición APRS {#aprs}

En Europa, APRS funciona sobre todo en 144,800 MHz con AFSK a 1200 bit/s.

![Una baliza como posición APRS](scene:beacon)

1. Elige **Conexión › Baliza**, **Nueva** y después **Posición APRS**.
2. Introduce en **Posición** el locator, por ejemplo `JO40IC`, o coordenadas como `50.1100 8.6800`. Con el locator solo se transmite el
   centro de la cuadrícula, por si no quieres publicar la ubicación exacta.
3. Elige **Símbolo** y **Comentario**.
4. Comprueba la vista previa de la trama y haz clic en **Enviar**.

La ruta por defecto es `APRS WIDE2-1`, es decir, una repetición por un digipeater. Para estaciones móviles y portátiles de poca potencia
es habitual `APRS WIDE1-1 WIDE2-1`. Las rutas más largas cargan el canal sin necesidad.

Usa para APRS un SSID distinto del de las conexiones.

## Transmisión periódica {#repeat}

**Repetir cada** fija el intervalo, de 1 a 1440 minutos. Para estaciones fijas son adecuados 30 minutos; para balizas de texto, más bien
más.

Un icono a la derecha de la barra de menús indica que hay balizas activas. La lista de **Conexión › Baliza** contiene todas las balizas
periódicas con su última y su próxima transmisión. La casilla activa y desactiva una baliza; **Nueva**, **Modificar** y **Eliminar**
gestionan las entradas.

Las balizas terminan con el programa; si Paxon sigue sin ventana [en segundo plano](page:connecting#quit), también ellas se siguen
transmitiendo. **Seguir enviando tras un reinicio** las continúa en el siguiente inicio. En ambos casos, el transmisor funciona sin
vigilancia.

Si una baliza espera más de un minuto a que el canal quede libre con soundmodem, módem AATiS, 6PACK, TNC7multi o PR430, esa transmisión se omite.

## Variables {#variables}

El texto y el comentario se evalúan de nuevo en cada transmisión:

| Variable | Valor |
|---|---|
| `%T`, `%D` | hora, fecha |
| `%C` | indicativo propio |
| `%V`, `%U` | versión y tiempo en marcha de Paxon |
| `%(weather.txt)` | primera línea del archivo `weather.txt` de la carpeta `Beacons`, junto al archivo de configuración |
| `%%` | signo de porcentaje |

::: since 4.0.4069
| Variable | Valor |
|---|---|
| `%M` | indicativos con correo pendiente en la BBS integrada; si no, `none` |
:::

Si falta el archivo o su primera línea está vacía, la transmisión se omite; la lista muestra el motivo.

## Recibir APRS {#others}

El [monitor](page:monitor) decodifica tramas APRS:

- posiciones con locator, rumbo y altitud, también con los decimales adicionales de `!DAO!`,
- potencia, antena y alcance (`PHG`, `RNG`),
- estado y equipo de estaciones Mic-E, sentencias NMEA sin procesar de receptores GPS,
- objetos, mensajes, meteorología y telemetría, esta con los valores tal como se transmiten.

No hay representación en un mapa; para eso se puede usar un [programa APRS a través de Paxon](page:other-programs).

::: more
Las tramas UI se envían a mano desde el monitor: con el monitor seleccionado, **Conectar** ajusta el destino y la ruta.
:::
