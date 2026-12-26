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
