Paxon lleva una lista de todas las estaciones escuchadas y reconstruye, a partir de las tramas del canal, el texto de conexiones ajenas.

## Estaciones escuchadas {#heard}

`F12` muestra la lista debajo del monitor, con la última estación escuchada en primer lugar:

![La lista de las estaciones escuchadas](scene:heard)

| Columna | Significado |
|---|---|
| **Escuchada** | hora; en entradas más antiguas, con fecha |
| **Canal** | canal de radio |
| **Ruta** | **directo** o los digipeaters por los que ha pasado |
| **Tramas** | número de tramas recibidas |
| **Señal** | nivel y calidad de la última trama, con el soundmodem y con AXUDP versión 2 (ahí, del receptor remoto) |

Un doble clic abre **Conectar** con el indicativo, la ruta de digipeaters invertida y el canal de radio. La conexión ocupa el siguiente
canal libre.

**directo** solo indica que recibes la estación sin digipeater; el trayecto inverso puede ser peor.

## Seguir conexiones {#follow}

**Ver › Seguir una conexión** une el texto de ambos sentidos en el orden correcto y elimina las repeticiones:

![DL2ABC-7 lee en la BBS DB0ABC](scene:follow)

La ventana muestra primero la conexión más reciente, incluidas las tramas ya recibidas; las demás se eligen en **Conexión**. Las tramas
no recibidas se señalan con «aquí faltan tramas».

Desde el monitor, **Seguir una conexión** en el menú contextual de una trama abre la ventana con su conexión.

::: tip
AX.25 transmite sin cifrar. Cualquier estación a tu alcance puede seguir también tus conexiones de esta manera.
:::

## Ping {#ping}

::: since 4.0.4065
El ping envía a una estación cinco tramas TEST una tras otra, sin conexión. La estación remota devuelve cada una (AX.25 2.2):

1. Elige **Herramientas › Ping**, o **Ping** en el menú contextual de una estación de la lista de estaciones escuchadas.
2. Comprueba **Estación y camino** (digipeaters después del indicativo), **Indicativo propio** y **Canal**.
3. Haz clic en **Iniciar**.

![Ping a DB0ABC: una trama quedó sin respuesta](scene:ping)

El **Tiempo de ida y vuelta** cuenta desde la entrega de la trama al dispositivo hasta la respuesta, es decir, incluye la espera del canal
libre y ambas transmisiones. Si no llega nada durante 10 segundos tras la transmisión, 10 segundos más por cada digipeater, la trama se
considera sin respuesta y sale la siguiente.

Las estaciones anteriores a AX.25 2.2 a menudo no conocen `TEST` y callan. Por eso, la falta de respuesta no significa que el trayecto
falle. Los TNC en modo host y PC/FlexNet no se ofrecen: en ellos es el dispositivo quien forma las tramas.
:::
